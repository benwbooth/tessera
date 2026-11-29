#!/usr/bin/env -S uv run --script
"""Exercise lazy background-tab restoration against real GUI and daemon builds.
Run inside `nix develop`: uv run scripts/test-session-restore.py.
"""
import json
import os
from pathlib import Path
import shutil
import socket
import struct
import subprocess
import tempfile
import time

repo = Path(__file__).resolve().parent.parent
with tempfile.TemporaryDirectory(prefix="tessera-restore-") as scratch:
    root = Path(scratch)
    # Use the GUI runtime paths, without inheriting another app instance's
    # session configuration or test hooks.
    allowed = ("PATH", "HOME", "USER", "LOGNAME", "LANG", "LD_LIBRARY_PATH", "QT_PLUGIN_PATH", "QML2_IMPORT_PATH", "QML_IMPORT_PATH", "QT_QPA_PLATFORM_PLUGIN_PATH", "QTWEBENGINEPROCESS_PATH", "LIBGL_DRIVERS_PATH", "FONTCONFIG_FILE", "NIX_SSL_CERT_FILE", "SSL_CERT_FILE")
    env = {k: os.environ[k] for k in allowed if k in os.environ}
    for name in ("state", "config", "runtime", "data"):
        (root / name).mkdir(mode=0o700)
    env.update(XDG_STATE_HOME=str(root / "state"), XDG_CONFIG_HOME=str(root / "config"), XDG_RUNTIME_DIR=str(root / "runtime"), XDG_DATA_HOME=str(root / "data"), QT_QPA_PLATFORM="offscreen", QT_QUICK_BACKEND="software", QTWEBENGINE_DISABLE_SANDBOX="1", SHELL="/bin/sh", TESSERA_SHOT_DELAY="3500")
    sock = root / "runtime/tessera-daemon.sock"
    binary = root / "tesserad"
    shutil.copy2(repo / "target/debug/tesserad", binary)
    gui_binary = root / "tessera"
    shutil.copy2(repo / "target/debug/tessera", gui_binary)
    with (root / "daemon.log").open("w") as log:
        daemon = subprocess.Popen([str(binary), "--socket", str(sock)], env=env, stdout=log, stderr=log)
        try:
            deadline = time.monotonic() + 10
            while not sock.exists():
                assert time.monotonic() < deadline, "daemon failed to start"
                time.sleep(0.05)

            def request(tag, value=None):
                with socket.socket(socket.AF_UNIX) as conn:
                    conn.settimeout(10)
                    conn.connect(str(sock))
                    payload = b"" if value is None else json.dumps(value).encode()
                    conn.sendall(struct.pack("<I", len(payload) + 1) + bytes([tag]) + payload)
                    if tag == 8:
                        return

                    def read(count):
                        result = b""
                        while len(result) < count:
                            chunk = conn.recv(count - len(result))
                            assert chunk, "daemon disconnected"
                            result += chunk
                        return result

                    size = struct.unpack("<I", read(4))[0]
                    frame = read(size)
                    return json.loads(frame[1:])

            ids = [request(1, dict(cols=80, rows=24, cwd=scratch, command="sleep 300", term="", input="", scrollback=100)) for _ in range(3)]
            state = root / "state/tessera"
            state.mkdir(exist_ok=True)
            layout_path = state / "last-layout.json"
            layout_path.write_text(json.dumps(dict(current=0, tabs=[dict(profile="Default", root=dict(t="pane", profile="Default", cwd=scratch, id=sid, mode="terminal")) for sid in ids])))

            def saved_ids(node):
                if node.get("t") == "pane":
                    return [node.get("id")]
                return [sid for child in node.get("c", []) for sid in saved_ids(child)]

            for iteration in range(3):
                with (root / f"gui-{iteration}.log").open("w") as gui_log:
                    subprocess.run([str(gui_binary), "--screenshot", str(root / f"window-{iteration}.png")], env=env, stdout=gui_log, stderr=gui_log, timeout=45, check=True)
                layout = json.loads(layout_path.read_text())
                restored = [sid for tab in layout["tabs"] for sid in saved_ids(tab["root"])]
                assert sorted(restored) == sorted(ids), (iteration, "lost background attachment IDs", restored)
                sessions = request(6)
                assert sorted(s["id"] for s in sessions) == sorted(ids), (iteration, "created replacement shells", sessions)
                print(f"Restart {iteration + 1}: three original sessions, all saved IDs retained")
        finally:
            for sid in locals().get("ids", []):
                try:
                    request(8, sid)
                except OSError:
                    pass
            daemon.terminate()
            daemon.wait(timeout=10)
