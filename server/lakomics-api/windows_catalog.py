"""Windows handle-based catalog locks and retention operations."""
from contextlib import contextmanager, ExitStack
import ctypes as c
from ctypes import wintypes as w
import os
from pathlib import Path
import stat

kernel = c.WinDLL("kernel32", use_last_error=True)
kernel.CreateFileW.argtypes = [w.LPCWSTR, w.DWORD, w.DWORD, c.c_void_p, w.DWORD, w.DWORD, w.HANDLE]
kernel.CreateFileW.restype = w.HANDLE
kernel.CloseHandle.argtypes = [w.HANDLE]
kernel.LockFileEx.argtypes = [w.HANDLE, w.DWORD, w.DWORD, w.DWORD, w.DWORD, c.c_void_p]
kernel.SetFileInformationByHandle.argtypes = [w.HANDLE, w.INT, c.c_void_p, w.DWORD]
OPEN_REPARSE_POINT = 0x00200000
BACKUP_SEMANTICS = 0x02000000
GENERIC_READ = 0x80000000
DELETE = 0x10000
SHARE_READ = 1
SHARE_WRITE = 2
OPEN_EXISTING = 3
OPEN_ALWAYS = 4
LOCK_IMMEDIATELY = 1
LOCK_EXCLUSIVE = 2
FILE_DISPOSITION_INFO = 4


@contextmanager
def _pin(path, access=GENERIC_READ, *, directory=False, create=False, writable=True):
    # Refuse renames and deletion while the caller uses this exact path. Never
    # follow a junction or a symlink even if the entry changed during discovery.
    flags = OPEN_REPARSE_POINT | (BACKUP_SEMANTICS if directory else 0)
    sharing = SHARE_READ | (SHARE_WRITE if writable else 0)
    handle = kernel.CreateFileW(str(path), access, sharing, None,
                                OPEN_ALWAYS if create else OPEN_EXISTING, flags, None)
    if handle == w.HANDLE(-1).value:
        raise c.WinError(c.get_last_error())
    try:
        attrs = os.lstat(path).st_file_attributes
        if attrs & stat.FILE_ATTRIBUTE_REPARSE_POINT or bool(attrs & stat.FILE_ATTRIBUTE_DIRECTORY) != directory:
            raise OSError(f"Unexpected catalog path type: {path}")
        yield handle
    finally:
        kernel.CloseHandle(handle)


class PinnedDirectory:
    """Keep ancestors pinned for the complete plan, including the delete phase."""

    def __init__(self, path):
        self.path = Path(os.path.abspath(path))
        with ExitStack() as stack:
            for part in [*reversed(self.path.parents), self.path]:
                stack.enter_context(_pin(part, access=0, directory=True))
            self._pins = stack.pop_all()

    def close(self):
        self._pins.close()

    def __fspath__(self):
        return str(self.path)


@contextmanager
def shared_file(path, *, writable=True):
    with _pin(path, writable=writable):
        with open(path, "rb") as stream:
            yield stream


@contextmanager
def lock(path, exclusive, blocking):
    # A separate synchronous handle per acquisition. Handle close releases the
    # byte range, including when a process exits without normal cleanup.
    with _pin(path, create=True) as handle:
        flags = (LOCK_EXCLUSIVE if exclusive else 0) | (0 if blocking else LOCK_IMMEDIATELY)
        overlapped = (c.c_size_t * 4)()
        if kernel.LockFileEx(handle, flags, 0, 1, 0, c.byref(overlapped)):
            yield True
        elif not blocking and c.get_last_error() == 33:  # ERROR_LOCK_VIOLATION
            yield False
        else:
            raise c.WinError(c.get_last_error())


def remove_entry(path, expected):
    # Delete through the verified handle, never through a second path lookup.
    # A file open in SQLite may refuse DELETE. The next prune retries it.
    with _pin(path, GENERIC_READ | DELETE, writable=False) as handle:
        actual = os.lstat(path)
        if (not os.path.samestat(actual, expected) or actual.st_mode != expected.st_mode
                or actual.st_size != expected.st_size or actual.st_mtime_ns != expected.st_mtime_ns):
            raise ValueError("file replaced; retained")
        delete = w.BOOL(True)
        if not kernel.SetFileInformationByHandle(handle, FILE_DISPOSITION_INFO,
                                                c.byref(delete), c.sizeof(delete)):
            raise c.WinError(c.get_last_error())
