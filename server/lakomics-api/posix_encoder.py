"""Linux counterparts of windows_encoder. The production API host runs Linux."""
import os
import resource
import selectors
import time

#: The host has one CPU and serves requests while this process encodes.
NICENESS = 10


def bound_encoder(memory, cpu):
    """Called only in the encoder child. Tools inherit both limits."""
    os.nice(NICENESS)
    _soft, hard = resource.getrlimit(resource.RLIMIT_AS)
    limit = memory if hard == resource.RLIM_INFINITY else min(memory, hard)
    resource.setrlimit(resource.RLIMIT_AS, (limit, limit))
    resource.setrlimit(resource.RLIMIT_CPU, (cpu, cpu + 5))
    return resource.getrlimit(resource.RLIMIT_AS)[0] == limit


def read_pipes(process, deadline, output_limit, error_limit, chunk_size):
    """Drain both pipes without blocking on a partial frame."""
    output = bytearray()
    error_bytes = 0
    with selectors.DefaultSelector() as selector:
        for pipe in (process.stdout, process.stderr):
            os.set_blocking(pipe.fileno(), False)
            selector.register(pipe.fileno(), selectors.EVENT_READ)
        while selector.get_map():
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                return b"", False, True
            for key, _events in selector.select(timeout=remaining):
                try:
                    chunk = os.read(key.fd, chunk_size)
                except BlockingIOError:
                    continue
                if not chunk:
                    selector.unregister(key.fd)
                elif key.fd == process.stdout.fileno():
                    if len(output) + len(chunk) > output_limit:
                        return b"", True, False
                    output.extend(chunk)
                else:
                    error_bytes += len(chunk)
                    if error_bytes > error_limit:
                        return b"", True, False
    return bytes(output), False, False
