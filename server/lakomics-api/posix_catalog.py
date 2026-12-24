"""Linux counterparts of windows_catalog. The production API host runs Linux."""
from contextlib import contextmanager
import fcntl
import os
from pathlib import Path


class PinnedDirectory:
    """Keep the directory itself open and reach its files through that descriptor."""

    def __init__(self, path):
        path = Path(os.path.abspath(path))
        fd = os.open(path.anchor, os.O_RDONLY | os.O_DIRECTORY)
        try:
            for part in path.parts[1:]:
                child = os.open(part, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW, dir_fd=fd)
                os.close(fd)
                fd = child
        except BaseException:
            os.close(fd)
            raise
        self._fd = fd

    def close(self):
        if self._fd is not None:
            os.close(self._fd)
            self._fd = None

    def __fspath__(self):
        return f"/proc/self/fd/{self._fd}"


@contextmanager
def shared_file(path, *, writable=True):
    """``writable`` limits sharing on Windows. Callers here hold the catalog lock."""
    with os.fdopen(os.open(path, os.O_RDONLY | os.O_NOFOLLOW), "rb") as stream:
        yield stream


@contextmanager
def lock(path, exclusive, blocking):
    # flock belongs to the open file description, so each acquisition opens its own.
    fd = os.open(path, os.O_RDONLY | os.O_CREAT | os.O_NOFOLLOW, 0o644)
    try:
        # The API and an operator command may run under different umasks.
        if os.fstat(fd).st_mode & 0o777 != 0o644:
            try:
                os.fchmod(fd, 0o644)
            except OSError:
                pass
        try:
            fcntl.flock(fd, (fcntl.LOCK_EX if exclusive else fcntl.LOCK_SH)
                        | (0 if blocking else fcntl.LOCK_NB))
        except BlockingIOError:
            yield False
            return
        yield True
    finally:
        os.close(fd)


def remove_entry(path, expected):
    actual = os.lstat(path)
    # Removing another name of the same file changes only the link count and ctime.
    if (not os.path.samestat(actual, expected) or actual.st_mode != expected.st_mode
            or actual.st_size != expected.st_size or actual.st_mtime_ns != expected.st_mtime_ns):
        raise ValueError("file replaced; retained")
    os.unlink(path)
