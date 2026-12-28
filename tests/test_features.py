#!/usr/bin/env python3
"""End-to-end feature test suite for Tessera (CLI + UIPROBE_SCRIPT)."""

import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
BIN = REPO / "out" / "tessera"
if not BIN.exists():
    BIN = Path.home() / ".local" / "bin" / "tessera"


def make_isolated_env(td: Path, script: Path | None = None, out_dir: Path | None = None) -> dict[str, str]:
    env = os.environ.copy()
    for k in ("XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME", "XDG_STATE_HOME"):
        p = td / k.lower()
        p.mkdir(parents=True, exist_ok=True)
        env[k] = str(p)
    env["BEN_NO_CRASH_UI"] = "1"
    env["BEN_UI_PERF"] = "1"
    if script is not None:
        env["UIPROBE_SCRIPT"] = str(script)
    else:
        env.pop("UIPROBE_SCRIPT", None)
    if out_dir is not None:
        out_dir.mkdir(parents=True, exist_ok=True)
        env["UIPROBE_OUT"] = str(out_dir)
    else:
        env.pop("UIPROBE_OUT", None)
    return env


def find_nodes(node: dict, pred, out: list | None = None) -> list:
    if out is None:
        out = []
    if pred(node):
        out.append(node)
    for c in node.get("c", []):
        find_nodes(c, pred, out)
    return out


def sha256_file(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run_probe(td: Path, name: str, script_lines: list[str], timeout: int = 45) -> tuple[int, str, Path]:
    script_path = td / f"{name}.probe"
    out_dir = td / f"{name}_out"
    log_path = td / f"{name}.log"
    script_path.write_text("\n".join(script_lines) + "\n", encoding="utf-8")
    env = make_isolated_env(td, script=script_path, out_dir=out_dir)
    with log_path.open("w", encoding="utf-8") as lf:
        try:
            proc = subprocess.run(
                [str(BIN)],
                env=env,
                stdout=lf,
                stderr=subprocess.STDOUT,
                timeout=timeout,
            )
        except subprocess.TimeoutExpired as exc:
            tail = log_path.read_text(encoding="utf-8", errors="replace")[-1500:]
            raise RuntimeError(f"probe {name!r} timed out after {timeout}s; log tail:\n{tail}") from exc
    log_txt = log_path.read_text(encoding="utf-8", errors="replace")
    return proc.returncode, log_txt, out_dir


def test_cli_guide_html(td: Path) -> None:
    env = make_isolated_env(td)

    # bensh guide
    bensh_out = td / "guide_bensh.html"
    r1 = subprocess.run(
        [str(BIN), "--guide-html", "bensh", str(bensh_out)],
        env=env,
        capture_output=True,
        text=True,
        timeout=20,
    )
    assert r1.returncode == 0, f"--guide-html bensh failed rc={r1.returncode}: {r1.stderr}"
    html1 = bensh_out.read_text(encoding="utf-8")
    assert "<nav>" in html1 and "Contents" in html1, "bensh guide HTML missing <nav> or Contents"

    # bash guide
    bash_out = td / "guide_bash.html"
    r2 = subprocess.run(
        [str(BIN), "--guide-html", "bash", str(bash_out)],
        env=env,
        capture_output=True,
        text=True,
        timeout=20,
    )
    assert r2.returncode == 0, f"--guide-html bash failed rc={r2.returncode}: {r2.stderr}"
    html2 = bash_out.read_text(encoding="utf-8")
    assert "<nav>" in html2 and "Contents" in html2 and "Bash" in html2, "bash guide HTML missing expected content"


def test_interactive_features(td: Path) -> None:
    # Phase 1: discover clickable coordinates dynamically on initial launch
    rc0, log0, out0 = run_probe(
        td,
        "discover",
        [
            "wait 500",
            "paint",
            "wait 500",
            "clickables clicks",
            "quit",
        ],
    )
    assert rc0 == 0, f"discover probe failed rc={rc0}\n{log0[-600:]}"
    clicks = json.loads((out0 / "clicks.json").read_text(encoding="utf-8"))

    def find_click(substr: str) -> tuple[int, int]:
        for c in clicks:
            if substr in c.get("path", ""):
                return int(c["x"]), int(c["y"])
        raise AssertionError(f"Clickable matching {substr!r} not found in {clicks}")

    menu_x, menu_y = find_click("MacMenuButton#control")
    title_x, title_y = find_click("ChromeTitleArea#ta")
    tab0_x, tab0_y = find_click("TabButtonX#tab")
    new_term_x, new_term_y = find_click("SplitButton#sb/Item#terminalPane")
    new_nb_x, new_nb_y = find_click("SplitButton#sb/Item#notebookPane")
    term_x, term_y = find_click("TerminalView#term")
    compose_x, compose_y = find_click("ComposeBox#box/Flickable#flick/TextEdit#edit")

    # Phase 2: exercise PTY execution, scrolling, titlebar drag, notebook view, tabs, AppMenu+submenu, clean close
    pty_marker = td / "pty_feat_ok.txt"
    rc1, log1, out1 = run_probe(
        td,
        "features",
        [
            "wait 400",
            "paint",
            "wait 800",
            "dump s0_init",
            "shot s0_before_pty",
            # 1. Live PTY execution: echo feat_ok + generate scrollback
            f"click {compose_x} {compose_y}",
            "wait 150",
            f"type echo feat_ok; echo feat_ok > {pty_marker}; seq 1 45",
            "wait 150",
            "key Return",
            "wait 1200",
            "shot s1_after_pty",
            # 2. Scrolling (wheel up into scrollback, then back down)
            f"wheel {term_x} {term_y} 120",
            "wait 100",
            f"wheel {term_x} {term_y} 120",
            "wait 100",
            f"wheel {term_x} {term_y} 120",
            "wait 200",
            "shot s2_scroll_up",
            f"wheel {term_x} {term_y} -120",
            "wait 100",
            f"wheel {term_x} {term_y} -120",
            "wait 100",
            f"wheel {term_x} {term_y} -120",
            "wait 200",
            "shot s2_scroll_down",
            # 3. Titlebar drag
            f"press {title_x} {title_y}",
            "wait 80",
            f"move {title_x + 80} {title_y + 25}",
            "wait 80",
            f"release {title_x + 80} {title_y + 25}",
            "wait 150",
            "dump s3_after_drag",
            # 4. Toggle lazy NotebookView (click notebookPane while 1 tab is open)
            f"click {new_nb_x} {new_nb_y}",
            "wait 800",
            "dump s4_notebook",
            # 5. Create & switch tabs (switch back to tab 0, then create another terminal tab via Ctrl+Shift+T)
            f"click {tab0_x} {tab0_y}",
            "wait 300",
            "dump s5_tab0",
            "key T ctrl+shift",
            "wait 500",
            "dump s6_tab3",
            # 6. Open AppMenu + Shell submenu
            f"click {menu_x} {menu_y}",
            "wait 300",
            "clickables c7_menu",
            "move 108 56",
            "wait 200",
            "click 108 56",
            "wait 300",
            "clickables c8_submenu",
            "key Escape",
            "wait 150",
            # 7. Clean close
            "quit",
        ],
        timeout=60,
    )
    assert rc1 == 0, f"features probe failed rc={rc1}\n{log1[-800:]}"

    # Assert 1: Live PTY execution produced feat_ok AND changed rendered terminal pixels
    assert pty_marker.exists(), "PTY command did not execute (marker file missing)"
    marker_txt = pty_marker.read_text(encoding="utf-8").strip()
    assert marker_txt == "feat_ok", f"Expected PTY output 'feat_ok', got {marker_txt!r}"
    h_before = sha256_file(out1 / "s0_before_pty.png")
    h_after = sha256_file(out1 / "s1_after_pty.png")
    assert h_before != h_after, "Terminal screenshot did not change after PTY execution"

    # Assert 2: Scrolling changed rendered viewport pixels and scrolled back
    h_up = sha256_file(out1 / "s2_scroll_up.png")
    h_down = sha256_file(out1 / "s2_scroll_down.png")
    assert h_up != h_after, "Wheel scroll up did not change terminal viewport"
    assert h_down != h_up, "Wheel scroll down did not change terminal viewport back"

    # Assert 3: Titlebar drag kept window alive and intact
    d_drag = json.loads((out1 / "s3_after_drag.json").read_text(encoding="utf-8"))
    assert len(d_drag) >= 1 and d_drag[0]["w"] > 0 and d_drag[0]["h"] > 0, "Window missing after titlebar drag"

    # Assert 4: Lazy NotebookView instantiated and Notebook toolbar appeared
    d_nb = json.loads((out1 / "s4_notebook.json").read_text(encoding="utf-8"))
    root_nb = d_nb[0]["root"]
    nb_views = find_nodes(root_nb, lambda n: n.get("t") == "NotebookView")
    nb_texts = [n.get("text", "") for n in find_nodes(root_nb, lambda n: "text" in n and n.get("text"))]
    assert len(nb_views) >= 1, "NotebookView item was not instantiated"
    assert "Notebook" in nb_texts, f"'Notebook' toolbar label missing; found texts={nb_texts[:25]}"
    assert any("Run All" in t for t in nb_texts), f"'Run All' notebook toolbar button missing; found={nb_texts[:25]}"
    assert "+ Code" in nb_texts and "+ Markdown" in nb_texts, "Notebook cell buttons missing"

    # Assert 5: Tabs created & switched
    d_init = json.loads((out1 / "s0_init.json").read_text(encoding="utf-8"))
    tabs_init = find_nodes(d_init[0]["root"], lambda n: n.get("t") == "TabButtonX")
    tabs_nb = find_nodes(root_nb, lambda n: n.get("t") == "TabButtonX")
    d_tab0 = json.loads((out1 / "s5_tab0.json").read_text(encoding="utf-8"))
    d_tab3 = json.loads((out1 / "s6_tab3.json").read_text(encoding="utf-8"))
    tabs_tab3 = find_nodes(d_tab3[0]["root"], lambda n: n.get("t") == "TabButtonX")
    assert len(tabs_init) == 1, f"Expected 1 initial tab, got {len(tabs_init)}"
    assert len(tabs_nb) == 2, f"Expected 2 tabs after Notebook tab, got {len(tabs_nb)}"
    # After clicking tab 0, NotebookView should no longer be visible
    nb_on_tab0 = find_nodes(d_tab0[0]["root"], lambda n: n.get("t") == "NotebookView")
    assert len(nb_on_tab0) == 0, "Switching back to tab 0 did not hide NotebookView"
    # After Ctrl+Shift+T (or new terminal tab), we have 3 tabs
    assert len(tabs_tab3) == 3, f"Expected 3 tabs after Ctrl+Shift+T, got {len(tabs_tab3)}"

    # Assert 6: AppMenu opened with top-level items AND Shell submenu opened
    c_menu = json.loads((out1 / "c7_menu.json").read_text(encoding="utf-8"))
    menu_labels = {c.get("label", "") for c in c_menu if "Menu" in c.get("path", "")}
    for req in ("Shell", "Edit", "View", "Preferences…", "Quit Tessera"):
        assert req in menu_labels, f"AppMenu missing {req!r}; got {sorted(menu_labels)}"

    c_sub = json.loads((out1 / "c8_submenu.json").read_text(encoding="utf-8"))
    sub_labels = {c.get("label", "") for c in c_sub if "Menu" in c.get("path", "")}
    for req in ("New Terminal Tab", "New Notebook Tab", "Split Right", "Close Tab"):
        assert req in sub_labels, f"AppMenu Shell submenu missing {req!r}; got {sorted(sub_labels)}"


def test_complete_regressions(td: Path) -> None:
    ben_bin = Path("/home/ben/src/benos/out/ben")
    r = subprocess.run(
        [str(ben_bin), "lang", "test", str(REPO / "tests" / "test_complete_regression.ben")],
        cwd=str(REPO),
        capture_output=True,
        text=True,
        timeout=60,
    )
    assert r.returncode == 0, f"test_complete_regression.ben failed rc={r.returncode}:\n{r.stdout}\n{r.stderr}"
    assert "3 passed, 0 failed" in r.stdout, f"Unexpected test_complete_regression output:\n{r.stdout}"

    # UI regression: typing "if tr" in ComposeBox must NOT suggest "result/" or "Pictures/"
    rc0, log0, out0 = run_probe(
        td,
        "discover_comp",
        [
            "wait 500",
            "paint",
            "wait 400",
            "clickables clicks",
            "quit",
        ],
    )
    assert rc0 == 0, f"discover_comp failed rc={rc0}\n{log0[-600:]}"
    clicks = json.loads((out0 / "clicks.json").read_text(encoding="utf-8"))
    compose = next(
        ((int(c["x"]), int(c["y"])) for c in clicks if "ComposeBox#box/Flickable#flick/TextEdit#edit" in c.get("path", "")),
        None,
    )
    assert compose is not None, f"ComposeBox not found in {clicks}"
    cx, cy = compose
    rc1, log1, out1 = run_probe(
        td,
        "if_tr_comp",
        [
            "wait 400",
            "paint",
            "wait 600",
            f"click {cx} {cy}",
            "wait 150",
            "type if tr",
            "wait 400",
            "dump s_if_tr",
            "quit",
        ],
        timeout=45,
    )
    assert rc1 == 0, f"if_tr_comp probe failed rc={rc1}\n{log1[-600:]}"
    d = json.loads((out1 / "s_if_tr.json").read_text(encoding="utf-8"))
    texts = [n.get("text", "") for n in find_nodes(d[0]["root"], lambda n: "text" in n and n.get("text"))]
    assert "result/" not in texts, f"Inappropriate folder suggestion 'result/' shown for 'if tr': {texts}"
    assert "Pictures/" not in texts, f"Inappropriate folder suggestion 'Pictures/' shown for 'if tr': {texts}"


def test_syntax_ctrltap_tabclose_prompt(td: Path) -> None:
    # 1. BenLang unit/integration tests for SyntaxHighlighter & TesseraCtrlTap
    ben_bin = Path("/home/ben/src/benos/out/ben")
    r = subprocess.run(
        [str(ben_bin), "lang", "test", str(REPO / "tests" / "test_syntax_and_ctrltap.ben")],
        cwd=str(REPO),
        capture_output=True,
        text=True,
        timeout=180,
    )
    assert r.returncode == 0, f"test_syntax_and_ctrltap.ben failed rc={r.returncode}:\n{r.stdout}\n{r.stderr}"
    assert "2 passed, 0 failed" in r.stdout, f"Unexpected test_syntax_and_ctrltap output:\n{r.stdout}"

    # 2. E2E uiprobe: prompt alignment, ComposeBox syntax coloring, Shift+Return, and Tab close (×)
    rc0, log0, out0 = run_probe(
        td,
        "discover_ux",
        [
            "wait 500",
            "paint",
            "wait 500",
            "clickables clicks",
            "quit",
        ],
    )
    assert rc0 == 0, f"discover_ux failed rc={rc0}\n{log0[-600:]}"
    clicks = json.loads((out0 / "clicks.json").read_text(encoding="utf-8"))
    compose = next(
        ((int(c["x"]), int(c["y"])) for c in clicks if "ComposeBox#box/Flickable#flick/TextEdit#edit" in c.get("path", "")),
        None,
    )
    assert compose is not None, f"ComposeBox not found in {clicks}"
    cx, cy = compose

    rc1, log1, out1 = run_probe(
        td,
        "ux_fixes",
        [
            "wait 500",
            "paint",
            "wait 700",
            "shot s_prompt",
            f"click {cx} {cy}",
            "wait 150",
            "type if true; then echo hello; fi",
            "wait 700",
            "paint",
            "shot s_syntax",
            # Verify Shift+Return works as modifier (inserts newline instead of running)
            "key Return shift",
            "wait 150",
            "type echo line2",
            "wait 300",
            "dump d_multiline",
            # Open a second tab via Ctrl+Shift+T, then close it via its × close button
            "key T ctrl+shift",
            "wait 600",
            "paint",
            "dump d_two_tabs",
            "move 427 17",
            "wait 200",
            "paint",
            "shot s_tab_hover",
            "click 427 17",
            "wait 500",
            "paint",
            "dump d_after_close",
            "quit",
        ],
        timeout=60,
    )
    assert rc1 == 0, f"ux_fixes probe failed rc={rc1}\n{log1[-800:]}"

    # Assert tab close decremented 2 -> 1 with zero removeTab/retire/later/createQmlObject JS errors
    d_two = json.loads((out1 / "d_two_tabs.json").read_text(encoding="utf-8"))
    d_closed = json.loads((out1 / "d_after_close.json").read_text(encoding="utf-8"))
    tabs_two = find_nodes(d_two[0]["root"], lambda n: n.get("t") == "TabButtonX")
    tabs_closed = find_nodes(d_closed[0]["root"], lambda n: n.get("t") == "TabButtonX")
    assert len(tabs_two) == 2, f"Expected 2 tabs before close, got {len(tabs_two)}"
    assert len(tabs_closed) == 1, f"Expected 1 tab after clicking × close button, got {len(tabs_closed)}"
    for bad in ("removeTab", "retire", "createQmlObject"):
        assert bad not in log1, f"Unexpected JS error mentioning {bad!r} during tab close:\n{log1}"

    # Assert Shift+Return did NOT submit the command (Shift modifier prevented Return submission)
    d_ml = json.loads((out1 / "d_multiline.json").read_text(encoding="utf-8"))
    edits = find_nodes(d_ml[0]["root"], lambda n: n.get("t") == "TextEdit" and n.get("id") == "edit")
    assert any("if true; then echo hello; fi" in e.get("text", "") and "echo line2" in e.get("text", "") for e in edits), (
        f"Shift+Return unexpectedly submitted/cleared ComposeBox: {[e.get('text') for e in edits]}"
    )

    # Assert syntax screenshot differs from prompt screenshot and has non-empty PNGs
    for sname in ("s_prompt.png", "s_syntax.png", "s_tab_hover.png"):
        sp = out1 / sname
        assert sp.exists() and sp.stat().st_size > 5000, f"Missing/tiny screenshot {sname}"
    assert sha256_file(out1 / "s_prompt.png") != sha256_file(out1 / "s_syntax.png"), "ComposeBox did not render typed syntax command"


def main() -> int:
    assert BIN.exists(), f"Tessera binary not found at {BIN}"
    td = Path(tempfile.mkdtemp(prefix="t_"))
    tests = [
        ("cli_guide_html (bensh & bash)", test_cli_guide_html),
        ("complete_regressions (score_case, is_prefix_command, if tr)", test_complete_regressions),
        ("syntax_ctrltap_tabclose_prompt (SyntaxHighlighter, CtrlTap, Shift/Ctrl, Tab close, prompt)", test_syntax_ctrltap_tabclose_prompt),
        ("interactive_features (PTY, scroll, titlebar drag, NotebookView, tabs, AppMenu+submenu, clean close)", test_interactive_features),
    ]
    passed = 0
    try:
        for label, fn in tests:
            fn(td)
            passed += 1
            print(f"[PASS] {label}")
        print(f"ALL PASS ({passed}/{len(tests)})")
        return 0
    finally:
        shutil.rmtree(td, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
