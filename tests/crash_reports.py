"""Run with python3 tests/crash_reports.py /path/to/tessera /path/to/tesserad.

Only sends a signal to a new disposable daemon in a private runtime directory.
"""
import json
import os
from pathlib import Path
import resource
import signal
import subprocess
import sys
import tempfile
import time


def check(binary):
    with tempfile.TemporaryDirectory() as directory:
        root = Path(directory)
        env = dict(os.environ, HOME=directory, XDG_RUNTIME_DIR=directory,
                   XDG_STATE_HOME=directory, TESSERA_SOCKET=str(root / "missing/socket"),
                   BEN_NO_CRASH_UI="1", BEN_CRASH_DIR=directory, TESSERA_NO_SCOPE="1")
        args = [binary, "daemon"]
        result = subprocess.run(args, env=env, timeout=10, capture_output=True)
        assert result.returncode == 1, result
        path, = (root / "tessera/crashes").glob("incident-*.json")
        error = json.loads(path.read_text())
        assert error["component"] == "daemon" and error["event"] == "run-error"
        assert error["exit_code"] == 1 and error["reporter_build"]
        assert path.stat().st_mode & 0o777 == 0o600
        assert directory not in path.read_text()
        env["TESSERA_SOCKET"] = str(root / "socket")
        with subprocess.Popen(args, env=env) as proc:
            try:
                for _ in range(150):
                    if (root / "socket").is_socket():
                        break
                    time.sleep(0.02)
                assert (root / "socket").is_socket()
                proc.send_signal(signal.SIGSEGV)
                assert proc.wait(timeout=8) == 128 + signal.SIGSEGV
                report, = root.glob("*.json")
                data = json.loads(report.read_text())
                assert data["signal"] == "SIGSEGV" and data["frames"]
                print(binary, "startup error and native signal report passed", len(data["frames"]), "frames")
            finally:
                if proc.poll() is None:
                    proc.kill()


if __name__ == "__main__":
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    for executable in sys.argv[1:]:
        check(executable)
