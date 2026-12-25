# Server tests on Windows

The Cloud API is developed and tested on Windows. Production still runs on Linux, and `posix_catalog.py` and `posix_encoder.py` run only there. Check them on the Linux stage before a deployment. [A GitHub run](../../../.github/workflows/server-tests.yml) can test the server on Linux too, but only when started by hand, and a billing lock on the account stopped it on 2026-12-25. [requirements-test.txt](../requirements-test.txt) lists the packages that run needs. Use a prepared Windows Python environment and a local volume that supports hard links and byte-range locking. Catalog writers take shared locks. Cleanup takes an exclusive lock and retains files in use for a later pass. Run tests against disposable fixtures.

From the repository root in PowerShell 7.2 or later, run

```powershell
pwsh -NoProfile -File scripts/check-project.ps1 -Suite server
```

The runner uses `server/lakomics-api/.venv/Scripts/python.exe` unless `SERVER_PYTHON` is set. It runs `tests.parallel`, which spreads the test files over four processes and lists the slowest files. For a focused check in `server/lakomics-api` use `.\.venv\Scripts\python.exe -X utf8 -B -m unittest tests.test_catalog_auto_prune`, or `-m tests.parallel` followed by several modules (`-j 2` lowers the load).

## Automatic run after a commit

A commit that changes the server or its shared fixtures starts the whole suite in the background at low priority. It tests an export of the commit, so unfinished edits do not matter. A failure shows a Windows notification, and the next commit prints it again. The result and log are `last.json` and `log.txt` in `.git/server-tests/`. Install the hook once per clone from the repository root:

```powershell
server/lakomics-api/.venv/Scripts/python.exe -X utf8 scripts/server_tests_after_commit.py install
```

Delete `.git/hooks/post-commit` to turn it off.

## Test setup

`tests/__init__.py` turns off SQLite's disk sync for the throwaway databases. Locks, journals and WAL stay as shipped.

Image tests use [Pillow](../requirements-image-thumbnails.txt). For video, set `LAKOMICS_FFMPEG` and `LAKOMICS_FFPROBE` to trusted absolute paths to the Windows executables. The video samples need an ffmpeg built with libx264. The server defaults to `ffmpeg.exe` and `ffprobe.exe` beside the Python interpreter. The test runner can also resolve them from PATH for its server check. Check skips before claiming codec coverage. Each encoder starts inside a Windows job that limits CPU time and memory and stops remaining tools when it exits.

The default search regression tests use 100 synthetic Assets and 2,000 tag
memberships in an in-memory database. They check the real suggestion SQL with
`EXPLAIN QUERY PLAN`, indexed sparse-artist lookup, and returned IDs/counts
without wall-clock assertions. The 100,000-Asset / 2-million-membership fixture
and its timing bounds run only when explicitly enabled (including class setup):

```powershell
$previousPerf = $env:LAKOMICS_PERF
try {
    $env:LAKOMICS_PERF = '1'
    .\.venv\Scripts\python.exe -X utf8 -B -m unittest tests.test_asset_search_performance -v
} finally { $env:LAKOMICS_PERF = $previousPerf }
```

Keep this benchmark in a separate performance run on a consistent host; its
250 ms suggestion and 100 ms artist-page limits are hardware-sensitive. Skipping
it does not skip the small query-plan and result contracts.

`MutationFixture` contains setup and helpers only. Bookmark mutation, role, and
manga-index test classes each collect their own behavior cases, so importing or
inheriting the fixture does not repeat the bookmark mutation tests.

## Historical restricted runner: TestClient can stall before reaching a route

On 2026-10-02, the Codex sandbox stalled on the first HTTP request in discovery.
The same stall reproduced without FastAPI or application code:

```sh
timeout 10s .venv/bin/python - <<'PY'
from anyio.from_thread import start_blocking_portal
with start_blocking_portal() as portal:
    print(portal.call(lambda: "ok"), flush=True)
PY
```

Observed versions: Python 3.14, AnyIO 4.15.1, Starlette 1.6.0, FastAPI 0.141.1,
httpx 0.28.1. A stack dump showed the portal thread waiting in the selector and
the caller waiting on its future. Enabling asyncio debug logging in this probe
(`logging.basicConfig(level=logging.DEBUG)` and
`start_blocking_portal(backend_options={"debug": True})`) exposed
`PermissionError: [Errno 1] Operation not permitted` from
`asyncio.selector_events._write_to_self`, at `csock.send(b'\0')`. The sandbox
denies the event-loop wakeup socket write. Debug logging changed scheduling and
that probe completed despite the denied writes; it is not a reliable workaround.

This isolates an environment failure below the application routes, not a proven
application deadlock. Do not patch production code, skip HTTP coverage, or alter
the event loop to hide it. Use a runner whose normal policy permits these
wakeups for HTTP acceptance. Within a restricted runner, bound stalled runs and
report them as incomplete. The search module above calls route functions directly
and remains runnable, but does not establish HTTP transport acceptance.
