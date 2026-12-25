"""Run the server tests in the background after a commit that changes them.

  install   write the post-commit hook of this clone
  hook      called by that hook: report an earlier failure, start a run if needed
  run       test the committed files, repeat while newer commits need it

A run uses an export of HEAD, so unfinished edits do not affect it. The result
is in .git/server-tests/ and a failure also shows a Windows notification.
"""
import json
import msvcrt
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]
PYTHON = ROOT / "server/lakomics-api/.venv/Scripts/python.exe"
WATCHED = ("server/lakomics-api", "tests/fixtures", "_tools/app/src-tauri/src/library/fixtures",
           "_tools/app/src-tauri/src/library/folder_appearance.rs", "_tools/app/src/collections/avLimits.json")
NEEDED = ("server/lakomics-api", "tests/fixtures", "_tools/app/src-tauri/src",
          "_tools/app/src-tauri/migrations", "_tools/app/src/collections")
HOOK = """#!/bin/sh
# Installed by scripts/server_tests_after_commit.py
root=$(git rev-parse --show-toplevel)
python="$root/server/lakomics-api/.venv/Scripts/python.exe"
script="$root/scripts/server_tests_after_commit.py"
if [ -x "$python" ] && [ -f "$script" ]; then "$python" -X utf8 "$script" hook; fi
exit 0
"""
# Git gives hooks its own GIT_* variables, which would redirect git in the tests.
ENV = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
HIDDEN = subprocess.CREATE_NO_WINDOW


def git(*args):
    return subprocess.run(["git", *args], cwd=ROOT, env=ENV, check=True, text=True, encoding="utf-8",
                          stdout=subprocess.PIPE, creationflags=HIDDEN).stdout.strip()


def state_dir():
    path = Path(ROOT, git("rev-parse", "--git-common-dir"), "server-tests")
    path.mkdir(exist_ok=True)
    return path


def notify(title, text):
    script = """
$null = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
$xml = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent('ToastText02')
$lines = $xml.GetElementsByTagName('text')
$null = $lines.Item(0).AppendChild($xml.CreateTextNode($env:TOAST_TITLE))
$null = $lines.Item(1).AppendChild($xml.CreateTextNode($env:TOAST_TEXT))
$app = '{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\\WindowsPowerShell\\v1.0\\powershell.exe'
$toast = [Windows.UI.Notifications.ToastNotification]::new($xml)
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier($app).Show($toast)
"""
    return subprocess.run(["powershell.exe", "-NoProfile", "-NonInteractive", "-Command", script],
                          env={**ENV, "TOAST_TITLE": title, "TOAST_TEXT": text},
                          creationflags=HIDDEN, timeout=60).returncode


def test(commit, state):
    started = time.monotonic()
    env = dict(ENV)
    for name in ("ffmpeg", "ffprobe"):
        if found := shutil.which(name):
            env.setdefault("LAKOMICS_" + name.upper(), found)
    with tempfile.TemporaryDirectory(prefix="lakomics-tests-", ignore_cleanup_errors=True) as folder:
        archive = Path(folder, "head.tar")
        git("archive", "-o", str(archive), commit, *NEEDED)
        with tarfile.open(archive) as files:
            files.extractall(folder, filter="data")
        with open(state / "log.txt", "wb") as log:
            code = subprocess.run(
                [PYTHON, "-W", "ignore", "-X", "utf8", "-B", "-m", "tests.parallel"],
                cwd=Path(folder, "server/lakomics-api"), env=env, stdout=log, stderr=subprocess.STDOUT,
                creationflags=HIDDEN | subprocess.BELOW_NORMAL_PRIORITY_CLASS).returncode
    lines = (state / "log.txt").read_text("utf-8", "replace").strip().splitlines()
    return {"commit": commit, "ok": code == 0, "seconds": round(time.monotonic() - started),
            "summary": " / ".join(lines[-2:])}


def run():
    state = state_dir()
    with open(state / "lock", "w") as lock:
        try:
            msvcrt.locking(lock.fileno(), msvcrt.LK_NBLCK, 1)
        except OSError:
            return 0  # The active run looks for newer commits when it finishes.
        while True:
            commit = git("rev-parse", "HEAD")
            try:
                result = test(commit, state)
            except Exception as error:
                result = {"commit": commit, "ok": False, "seconds": 0, "summary": f"not run: {error}"}
            (state / "last.json").write_text(json.dumps(result, ensure_ascii=False, indent=1), "utf-8")
            if not git("diff", "--name-only", commit, "HEAD", "--", *WATCHED):
                break
    if not result["ok"]:
        notify("서버 테스트가 실패했어요", "Claude에게 \"서버 테스트 실패 봐줘\"라고 해 주세요.")
    return 0 if result["ok"] else 1


def hook():
    state = state_dir()
    try:
        last = json.loads((state / "last.json").read_text("utf-8"))
    except (OSError, ValueError):
        last = {"ok": True}
    if not last["ok"]:
        print(f"Server tests failed at {last['commit'][:8]}: {last['summary']}\n  See {state / 'log.txt'}")
    if git("diff-tree", "--root", "--no-commit-id", "--name-only", "-r", "-m", "HEAD", "--", *WATCHED):
        subprocess.Popen([PYTHON, "-X", "utf8", __file__, "run"], cwd=ROOT, env=ENV, close_fds=True,
                         stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
                         creationflags=HIDDEN | subprocess.CREATE_NEW_PROCESS_GROUP)
        print("Server tests started in the background.")
    return 0


def install():
    path = Path(ROOT, git("rev-parse", "--git-common-dir"), "hooks", "post-commit")
    if path.exists() and "server_tests_after_commit.py" not in path.read_text("utf-8"):
        print(f"{path} already holds another hook.")
        return 1
    path.write_text(HOOK, "utf-8", newline="\n")
    print(f"Installed {path}")
    return 0


if __name__ == "__main__":
    actions = {"install": install, "hook": hook, "run": run}
    if len(sys.argv) != 2 or sys.argv[1] not in actions:
        sys.exit(__doc__)
    sys.exit(actions[sys.argv[1]]())
