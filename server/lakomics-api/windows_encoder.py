"""Windows resource limits for the isolated thumbnail encoder and its tools."""
import ctypes as c
from ctypes import wintypes as w
import msvcrt
import os
import time

kernel = c.WinDLL("kernel32", use_last_error=True)
kernel.CreateJobObjectW.argtypes = [c.c_void_p, w.LPCWSTR]
kernel.CreateJobObjectW.restype = w.HANDLE
kernel.GetCurrentProcess.restype = w.HANDLE
kernel.SetInformationJobObject.argtypes = [w.HANDLE, w.INT, c.c_void_p, w.DWORD]
kernel.QueryInformationJobObject.argtypes = [w.HANDLE, w.INT, c.c_void_p, w.DWORD, c.c_void_p]
kernel.AssignProcessToJobObject.argtypes = [w.HANDLE, w.HANDLE]
kernel.CloseHandle.argtypes = [w.HANDLE]
kernel.PeekNamedPipe.argtypes = [w.HANDLE, c.c_void_p, w.DWORD, c.c_void_p,
                                 c.POINTER(w.DWORD), c.c_void_p]


class BasicLimits(c.Structure):
    _fields_ = [
        ("process_time", c.c_int64), ("job_time", c.c_int64), ("flags", w.DWORD),
        ("min_ws", c.c_size_t), ("max_ws", c.c_size_t), ("processes", w.DWORD),
        ("affinity", c.c_size_t), ("priority", w.DWORD), ("scheduling", w.DWORD),
    ]


class ExtendedLimits(c.Structure):
    _fields_ = [
        ("basic", BasicLimits), ("io", c.c_uint64 * 6),
        ("process_memory", c.c_size_t), ("job_memory", c.c_size_t),
        ("peak_process", c.c_size_t), ("peak_job", c.c_size_t),
    ]


EXTENDED_LIMIT_INFORMATION = 9
JOB_TIME = 0x4
JOB_MEMORY = 0x200
KILL_ON_JOB_CLOSE = 0x2000
_encoder_job = None


def bound_encoder(memory, cpu):
    """Called only in the encoder child before opening input or starting tools."""
    global _encoder_job
    job = kernel.CreateJobObjectW(None, None)
    if not job:
        return False
    try:
        limits = ExtendedLimits()
        flags = JOB_TIME | JOB_MEMORY | KILL_ON_JOB_CLOSE
        limits.basic.flags = flags
        limits.basic.job_time = cpu * 10_000_000
        limits.job_memory = memory
        if not kernel.SetInformationJobObject(job, EXTENDED_LIMIT_INFORMATION,
                                              c.byref(limits), c.sizeof(limits)):
            return False
        actual = ExtendedLimits()
        if not kernel.QueryInformationJobObject(job, EXTENDED_LIMIT_INFORMATION,
                                                c.byref(actual), c.sizeof(actual), None):
            return False
        if (actual.basic.flags & flags != flags or actual.job_memory != memory
                or actual.basic.job_time != limits.basic.job_time):
            return False
        if not kernel.AssignProcessToJobObject(job, kernel.GetCurrentProcess()):
            return False
        # Only this process owns the handle. Windows closes it on exit, even
        # when the API terminates the encoder while a tool is still running.
        _encoder_job = job
        return True
    finally:
        if _encoder_job != job:
            kernel.CloseHandle(job)


def read_pipes(process, deadline, output_limit, error_limit, chunk_size):
    """Drain both anonymous pipes without blocking on a partial frame."""
    output = bytearray()
    error_bytes = 0
    pipes = [process.stdout, process.stderr]
    while pipes:
        if time.monotonic() >= deadline:
            return b"", False, True
        idle = True
        for pipe in pipes.copy():
            available = w.DWORD()
            handle = msvcrt.get_osfhandle(pipe.fileno())
            if not kernel.PeekNamedPipe(handle, None, 0, None, c.byref(available), None):
                if c.get_last_error() != 109:  # ERROR_BROKEN_PIPE means EOF
                    raise c.WinError(c.get_last_error())
                pipes.remove(pipe)
                continue
            if not available.value:
                continue
            idle = False
            chunk = os.read(pipe.fileno(), min(available.value, chunk_size))
            if pipe is process.stdout:
                if len(output) + len(chunk) > output_limit:
                    return b"", True, False
                output.extend(chunk)
            else:
                error_bytes += len(chunk)
                if error_bytes > error_limit:
                    return b"", True, False
        if idle:
            time.sleep(0.002)
    return bytes(output), False, False
