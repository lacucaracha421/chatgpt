"""Run the server suite in a few processes: python -m tests.parallel [-j N] [module ...]

Each process imports the API once and takes test files from a shared queue.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor, as_completed
import io
from pathlib import Path
import sys
import time
import unittest


def run(module):
    stream, started = io.StringIO(), time.perf_counter()
    suite = unittest.defaultTestLoader.loadTestsFromName("tests." + module)
    result = unittest.TextTestRunner(stream=stream, verbosity=0).run(suite)
    good = result.wasSuccessful()
    return (module, result.testsRun, len(result.skipped), good,
            "" if good else stream.getvalue(), time.perf_counter() - started)


def main():
    parser = argparse.ArgumentParser(prog="python -m tests.parallel")
    parser.add_argument("-j", type=int, default=4, help="processes (default 4)")
    parser.add_argument("modules", nargs="*", help="for example test_cards")
    options = parser.parse_args()
    files = sorted(Path(__file__).parent.glob("test_*.py"), key=lambda p: -p.stat().st_size)
    modules = [m.removeprefix("tests.") for m in options.modules] or [p.stem for p in files]
    started, rows = time.perf_counter(), []
    with ProcessPoolExecutor(options.j) as pool:
        for done in as_completed([pool.submit(run, module) for module in modules]):
            rows.append(done.result())
            if not rows[-1][3]:
                print(rows[-1][4], flush=True)
    print("Slowest files: " + ", ".join(
        f"{r[0]} {r[5]:.0f}s" for r in sorted(rows, key=lambda r: -r[5])[:8]))
    failed = sorted(r[0] for r in rows if not r[3])
    total = sum(r[1] for r in rows)
    print(f"Ran {total} tests in {time.perf_counter() - started:.0f}s, skipped {sum(r[2] for r in rows)}")
    print("FAILED: " + ", ".join(failed) if failed else "OK")
    return 1 if failed or not total else 0


if __name__ == "__main__":
    sys.exit(main())
