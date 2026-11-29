//! tesserad end to end: a real tesserad on a scratch socket, driven the way
//! the window does. Shells keep their cells while no window is attached;
//! kernels keep running and hand over what they printed when a window comes
//! back.
#![cfg(unix)]

#[path = "../../src/proto.rs"]
#[allow(dead_code)]
mod proto;

use proto::*;
use serde_json::{json, Value};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::time::{Duration, Instant};

struct Daemon {
    child: Child,
    sock: PathBuf,
    dir: PathBuf,
}

impl Daemon {
    fn start(name: &str) -> Daemon {
        // A concurrent fork can inherit another copy's write descriptor until
        // exec closes it, causing ETXTBSY when that copy is launched. Finish
        // each copy and exec before another test opens its executable to write.
        static LAUNCH: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let launch = LAUNCH.lock().unwrap();
        // (Short: a socket's path is limited to ~100 bytes.)
        let dir = std::env::temp_dir().join(format!("tsd-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sock = dir.join("tessera-test.sock");
        // Devloop may replace the build during a long runtime matrix. Keep
        // this daemon on the exact binary under test, including its upgrade
        // watcher, rather than upgrading halfway through a cell.
        let binary = dir.join("tesserad");
        std::fs::copy(env!("CARGO_BIN_EXE_tesserad"), &binary).unwrap();
        let child = Command::new(binary)
            .arg("--socket")
            .arg(&sock)
            .env("XDG_STATE_HOME", dir.join("state"))
            .env("XDG_CONFIG_HOME", dir.join("config"))
            .env("XDG_RUNTIME_DIR", &dir)
            .env("SHELL", "/bin/sh")
            .spawn()
            .unwrap();
        drop(launch);
        let t = Instant::now();
        while UnixStream::connect(&sock).is_err() {
            assert!(t.elapsed() < Duration::from_secs(5), "tesserad didn't start");
            std::thread::sleep(Duration::from_millis(20));
        }
        Daemon { child, sock, dir }
    }

    fn conn(&self) -> UnixStream {
        let s = UnixStream::connect(&self.sock).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(20))).unwrap();
        s
    }

    fn rpc(&self, method: &str, params: Value) -> Value {
        let mut s = self.conn();
        write_json(&mut s, T_RPC, &json!({"method": method, "params": params})).unwrap();
        let (tag, p) = read_frame(&mut s).unwrap();
        assert_eq!(tag, T_RPC_REPLY, "{method}: {}", String::from_utf8_lossy(&p));
        serde_json::from_slice(&p).unwrap()
    }

    /// A new shell running `script` (sh): (its id, the attached connection).
    fn create(&self, script: &str) -> (String, UnixStream) {
        let mut s = self.conn();
        write_json(&mut s, T_CREATE, &Create { cols: 80, rows: 24, cwd: self.dir.display().to_string(), command: script.into(), term: String::new(), input: String::new(), scrollback: 100 }).unwrap();
        let (tag, p) = read_frame(&mut s).unwrap();
        assert_eq!(tag, T_ATTACHED);
        (serde_json::from_slice(&p).unwrap(), s)
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn wait_for(what: &str, secs: u64, mut f: impl FnMut() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(secs), "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A command as the shell integration reports it: its line, start, output, end.
fn command_script(line: &str, output: &str, status: i32) -> String {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(line);
    format!(r"printf '\033]1337;TesseraCommand={b64}\007\033]133;C\007{output}\n\033]133;D;{status}\007'")
}

#[test]
fn cells_are_kept_while_no_window_is_attached() {
    let d = Daemon::start("cells");
    // The window goes away at once; the command runs a moment later.
    let script = format!("sleep 0.5; {}; sleep 30", command_script("make test", "all passed", 3));
    let (id, s) = d.create(&script);
    drop(s);
    let kept = |d: &Daemon| d.rpc("cells.load", json!({"session": id})).as_str().unwrap_or("").to_string();
    wait_for("the cell", 10, || !kept(&d).is_empty());
    let line: Value = serde_json::from_str(kept(&d).lines().next().unwrap()).unwrap();
    assert_eq!(line["command"], "make test");
    assert_eq!(line["status"], 3);
    assert_eq!(line["id"], 1);
    use base64::Engine;
    let raw = base64::engine::general_purpose::STANDARD.decode(line["raw"].as_str().unwrap()).unwrap();
    assert!(String::from_utf8_lossy(&raw).contains("all passed"));
    // (The folder it ran in: the shell's.)
    assert_eq!(line["cwd"].as_str().unwrap(), d.dir.canonicalize().unwrap().to_str().unwrap());
}

#[test]
fn an_attached_window_gets_each_cells_id_before_its_start() {
    let d = Daemon::start("ids");
    let script = format!("sleep 0.3; {}; {}; sleep 30", command_script("one", "1", 0), command_script("two", "2", 0));
    let (_id, mut s) = d.create(&script);
    let mut seen = Vec::new();
    let mut out = Vec::new();
    let t = Instant::now();
    while (seen.len() < 2 || String::from_utf8_lossy(&out).matches("\x1b]133;D").count() < 2) && t.elapsed() < Duration::from_secs(10) {
        let (tag, p) = read_frame(&mut s).unwrap();
        match tag {
            T_CELL => {
                seen.push(serde_json::from_slice::<u64>(&p).unwrap());
                out.push(b'|');
            }
            T_OUTPUT => out.extend_from_slice(&p),
            _ => {}
        }
    }
    assert_eq!(seen, vec![1, 2]);
    // (Each id comes just before the output with that cell's start mark.)
    let text = String::from_utf8_lossy(&out);
    let marks: Vec<usize> = text.match_indices("|\x1b]133;C").map(|(i, _)| i).collect();
    assert_eq!(marks.len(), 2, "{text:?}");
}

#[test]
fn kernels_run_on_and_hand_over_what_they_said() {
    let d = Daemon::start("kernels");
    let key = "nb-test";
    // No window: started with no subscriber, everything is kept.
    let r = d.rpc("kernel.start", json!({"key": key, "spec": "tessera-sh-sh", "cwd": d.dir.display().to_string(), "pid": 0, "sub": 0}));
    assert_eq!(r["running"], false);
    let running = |d: &Daemon| d.rpc("kernel.running", json!({})).as_array().map(|a| a.iter().any(|k| k["key"] == key)).unwrap_or(false);
    wait_for("the kernel", 20, || running(&d));
    // (It reports idle once it's up: then it takes code.)
    let mut ran = false;
    wait_for("the run to be taken", 20, || {
        ran = ran || d.rpc("kernel.execute", json!({"key": key, "cell": "c1", "code": "echo out-one"})).as_bool() == Some(true);
        ran
    });
    std::thread::sleep(Duration::from_millis(1500));
    // A window comes back: it subscribes and attaches.
    let mut sub = d.conn();
    write_frame(&mut sub, T_SUBSCRIBE, b"").unwrap();
    let (tag, p) = read_frame(&mut sub).unwrap();
    assert_eq!(tag, T_SUBSCRIBED);
    let sid: u64 = serde_json::from_slice(&p).unwrap();
    let a = d.rpc("kernel.attach", json!({"key": key, "sub": sid}));
    assert!(a["kernels"].as_array().unwrap().iter().any(|k| k["key"] == key), "{a}");
    let said = a["events"].to_string();
    assert!(said.contains("out-one"), "what it printed meanwhile: {said}");
    assert!(said.contains("\"done\""), "{said}");
    // From now on, live over the subscription.
    assert_eq!(d.rpc("kernel.execute", json!({"key": key, "cell": "c2", "code": "echo out-two"})).as_bool(), Some(true));
    let t = Instant::now();
    let mut got = String::new();
    while !got.contains("out-two") && t.elapsed() < Duration::from_secs(10) {
        let (tag, p) = read_frame(&mut sub).unwrap();
        if tag == T_EVENT {
            got.push_str(&String::from_utf8_lossy(&p));
        }
    }
    assert!(got.contains("out-two"), "{got}");
    assert!(got.contains(key));
}

#[test]
fn a_sessions_kernels_end_with_it() {
    let d = Daemon::start("owned");
    let (id, s) = d.create("sleep 30");
    drop(s);
    let key = "nb-owned";
    d.rpc("kernel.start", json!({"key": key, "spec": "tessera-sh-sh", "cwd": "/", "pid": 0, "sub": 0, "session": id}));
    let running = |d: &Daemon| d.rpc("kernel.running", json!({})).as_array().map(|a| a.iter().any(|k| k["key"] == key)).unwrap_or(false);
    wait_for("the kernel", 20, || running(&d));
    let mut k = d.conn();
    write_json(&mut k, T_KILL_ID, &id).unwrap();
    wait_for("the kernel to stop with its session", 10, || !running(&d));
}

#[test]
fn notebooks_are_kept_by_session() {
    let d = Daemon::start("nb");
    assert_eq!(d.rpc("notebook.write", json!({"session": "abc", "text": "{\"cells\": []}"})), json!(""));
    assert_eq!(d.rpc("notebook.read", json!({"session": "abc"}))["text"], "{\"cells\": []}");
    assert!(Path::new(&d.dir.join("state/tessera/notebooks/abc.ipynb")).is_file());
    d.rpc("cells.forget", json!({"session": "abc"}));
    assert!(d.rpc("notebook.read", json!({"session": "abc"}))["error"].is_string());
}

#[test]
fn host_info_and_missing_nix() {
    let d = Daemon::start("info");
    let info = d.rpc("host.info", json!({}));
    assert!(info["no_nix"].as_str().unwrap().contains("install.determinate.systems"));
    assert!(info["state_dir"].as_str().unwrap().starts_with(d.dir.to_str().unwrap()));
}

/// Every backend must report the directory before handing control back,
/// without a window asking it to export. Nix fetches missing runtimes.
/// CWD_KERNELS=tessh,tessera-sh-sh,... limits the matrix for development.
#[test]
#[ignore]
fn kernels_report_directory_on_handoff() {
    let d = Daemon::start("cwd");
    // Keep the daemon alive while Nix fetches a runtime; none of the kernels
    // below is attached to this subscriber.
    let mut keepalive = d.conn();
    write_frame(&mut keepalive, T_SUBSCRIBE, b"").unwrap();
    assert_eq!(read_frame(&mut keepalive).unwrap().0, T_SUBSCRIBED);
    let dest = d.dir.join(std::env::var("CWD_DESTINATION").unwrap_or_else(|_| "src with 'quotes' and ü".into()));
    std::fs::create_dir(&dest).unwrap();
    let path = dest.to_str().unwrap();
    let q = serde_json::to_string(path).unwrap();
    let shell_q = format!("'{}'", path.replace('\'', "'\\''"));
    let cases = [
        ("tessera-sh-sh", format!("cd {shell_q}"), "pwd".to_string()),
        ("tessera-sh-nu", format!("cd {q}"), "print $env.PWD".to_string()),
        ("tessera-sh-tcsh", format!("cd {shell_q}"), "pwd".to_string()),
        ("tessera-sh-elvish", format!("cd '{}'", path.replace('\'', "''")), "echo $pwd".to_string()),
        ("tessh", format!("cd {shell_q}"), "import os\nprint (os.getcwd)".to_string()),
        ("tessera-nix-python", format!("import os; os.chdir({q})"), "import os; print(os.getcwd())".to_string()),
        ("tessera-r", format!("setwd({q})"), "cat(getwd())".to_string()),
        ("tessera-ruby", format!("Dir.chdir({q})"), "puts Dir.pwd".to_string()),
        ("tessera-repl-perl", format!("chdir({q}) or die $!;"), "use Cwd; use Encode; print decode('UTF-8', getcwd());".to_string()),
        ("tessera-repl-tcl", format!("cd {{{path}}}"), "puts [pwd]".to_string()),
        ("tessera-repl-php", format!("chdir({q});"), "echo getcwd();".to_string()),
        ("tessera-repl-racket", format!("(current-directory {q})"), "(display (current-directory))".to_string()),
        ("tessera-repl-sql", format!(".cd {q}"), ".shell pwd".to_string()),
        ("tessera-lua", format!("assert(require('lfs').chdir({q}))"), "print(require('lfs').currentdir())".to_string()),
        ("tessera-scheme", format!("(current-directory {q})"), "(display (current-directory))".to_string()),
        ("tessera-c", format!("#include <unistd.h>\nchdir({q});"), "puts(getcwd(NULL, 0));".to_string()),
        ("tessera-cpp", format!("#include <unistd.h>\nchdir({q});"), "puts(getcwd(NULL, 0));".to_string()),
        ("tessera-deno", format!("Deno.chdir({q});"), "console.log(Deno.cwd());".to_string()),
        ("tessera-julia", format!("cd({})", q.replace('$', "\\$")), "println(pwd())".to_string()),
        ("tessera-rust", format!("std::env::set_current_dir({q}).unwrap();"), "println!(\"{}\", std::env::current_dir().unwrap().display());".to_string()),
        ("tessera-go", format!("import \"os\"\nos.Chdir({q})"), "import \"fmt\"\np, _ := os.Getwd(); fmt.Println(p)".to_string()),
        ("tessera-haskell", format!("import System.Directory\nsetCurrentDirectory {q}"), "getCurrentDirectory >>= putStrLn".to_string()),
        ("tessera-octave", format!("cd('{}');", path.replace('\'', "''")), "disp(pwd());".to_string()),
        ("tessera-gnuplot", format!("cd '{}'", path.replace('\'', "''")), "print system('pwd')".to_string()),
        ("tessera-repl-fennel", format!("(assert ((. (require :lfs) :chdir) {q}))"), "(print ((. (require :lfs) :currentdir)))".to_string()),
        ("tessera-repl-swift", format!("import Glibc\n_ = chdir({q})"), "print(String(cString: getcwd(nil, 0)))".to_string()),
        ("tessera-repl-nim", format!("cd({q})"), "echo getCurrentDir()".to_string()),
        ("tessera-repl-crystal", format!("Dir.cd({q})"), "puts Dir.current".to_string()),
        ("tessera-repl-c-sharp", format!("System.IO.Directory.SetCurrentDirectory({q});"), "System.Console.WriteLine(System.IO.Directory.GetCurrentDirectory());".to_string()),
        ("tessera-repl-amber", format!("let target = {}\ntrust $ cd -- \"{{target}}\" $", q.replace('{', "\\{")), "trust $ pwd $".to_string()),
    ];
    let only = std::env::var("CWD_KERNELS").unwrap_or_default();
    let pid = 4_000_000_000u32;
    let envdir = d.dir.join("tessera-env");
    std::fs::create_dir_all(&envdir).unwrap();
    let env: Vec<u8> = std::env::vars().flat_map(|(k, v)| format!("{k}={v}\0").into_bytes()).collect();
    std::fs::write(envdir.join(pid.to_string()), env).unwrap();
    for (spec, change, query) in cases {
        if !only.is_empty() && !only.split(',').any(|s| s == spec) { continue; }
        for suffix in ["apply", "cwd"] { let _ = std::fs::remove_file(envdir.join(format!("{pid}.{suffix}"))); }
        d.rpc("kernel.start", json!({"key": spec, "spec": spec, "cwd": d.dir, "pid": pid}));
        let mut events = Vec::<Value>::new();
        let mut poll = |cell: Option<&str>| {
            wait_for(spec, 300, || {
                let a = d.rpc("kernel.attach", json!({"key": spec, "sub": 0}));
                events.extend(a["events"].as_array().unwrap().iter().map(|v| v["event"].clone()).filter(|e| e["type"] != "exec"));
                assert!(!events.iter().any(|e| e["state"] == "dead"), "{spec}: {events:?}");
                events.iter().any(|e| match cell {
                    Some(c) => e["type"] == "done" && e["cell"] == c,
                    None => e["type"] == "status" && e["state"] == "idle",
                })
            });
        };
        poll(None);
        d.rpc("kernel.sync", json!({"key": spec, "pid": pid, "cwd": d.dir}));
        assert_eq!(d.rpc("kernel.execute", json!({"key": spec, "cell": "cd", "code": change})), true);
        // Queue the next cell immediately. Its sync still carries the pane's
        // old directory: the completed handoff must win over that stale UI.
        d.rpc("kernel.sync", json!({"key": spec, "pid": pid, "cwd": d.dir}));
        assert_eq!(d.rpc("kernel.execute", json!({"key": spec, "cell": "pwd", "code": query})), true);
        poll(Some("pwd"));
        let cd = events.iter().find(|e| e["type"] == "done" && e["cell"] == "cd").unwrap();
        let pwd = events.iter().find(|e| e["type"] == "done" && e["cell"] == "pwd").unwrap();
        assert_eq!(cd["status"], "ok", "{spec}: {events:?}");
        assert_eq!(pwd["status"], "ok", "{spec}: {events:?}");
        assert_eq!(Path::new(cd["cwd_after"].as_str().unwrap()), dest, "{spec}: {events:?}");
        assert_eq!(Path::new(pwd["cwd"].as_str().unwrap()), dest, "{spec}: {events:?}");
        assert_eq!(Path::new(pwd["cwd_after"].as_str().unwrap()), dest, "{spec}: {events:?}");
        let output: String = events.iter().filter(|e| e["type"] == "output" && e["cell"] == "pwd")
            .flat_map(|e| [e["output"]["text"].as_str().unwrap_or(""), e["output"]["data"]["text/plain"].as_str().unwrap_or("")]).collect();
        assert!(output.contains(path), "{spec}: directory reported by the language disagrees: {output:?}");
        assert_eq!(Path::new(&std::fs::read_to_string(envdir.join(format!("{pid}.cwd"))).unwrap()), dest, "{spec}");
        // Another kernel (or the pane) hands back a different directory.
        // The same kernel must accept it without losing its session.
        std::fs::write(envdir.join(format!("{pid}.cwd")), d.dir.to_str().unwrap()).unwrap();
        d.rpc("kernel.sync", json!({"key": spec, "pid": pid, "cwd": dest}));
        assert_eq!(d.rpc("kernel.execute", json!({"key": spec, "cell": "back", "code": query})), true);
        let mut back = None;
        wait_for("the other kernel's directory", 30, || {
            let a = d.rpc("kernel.attach", json!({"key": spec, "sub": 0}));
            back = a["events"].as_array().unwrap().iter().find(|v| v["event"]["cell"] == "back" && v["event"]["type"] == "done").map(|v| v["event"].clone());
            back.is_some()
        });
        assert_eq!(Path::new(back.unwrap()["cwd_after"].as_str().unwrap()), d.dir, "{spec}: didn't accept another kernel's directory");
        eprintln!("{spec}: directory reported and handed back before next cell");
        d.rpc("kernel.stop", json!({"key": spec}));
    }
}

/// A JVM's real cwd stays fixed. Preserve its variables, report its actual
/// folder, and leave the shared notebook directory for other kernels alone.
#[test]
#[ignore]
fn fixed_kernels_preserve_state_and_report_their_actual_directory() {
    let d = Daemon::start("fixed-cwd");
    let mut keepalive = d.conn();
    write_frame(&mut keepalive, T_SUBSCRIBE, b"").unwrap();
    read_frame(&mut keepalive).unwrap();
    let dest = d.dir.join("next");
    std::fs::create_dir(&dest).unwrap();
    let pid = 4_000_000_001u32;
    let envdir = d.dir.join("tessera-env");
    std::fs::create_dir_all(&envdir).unwrap();
    let only = std::env::var("CWD_KERNELS").unwrap_or_default();
    let cases = [
        ("tessera-repl-java", "int directoryTestValue = 41;", "System.out.println(directoryTestValue + 1); java.nio.file.Files.writeString(java.nio.file.Path.of(\"relative-marker\"), \"ok\");"),
        ("tessera-repl-groovy", "directoryTestValue = 41", "println(directoryTestValue + 1); new File('relative-marker').text = 'ok'"),
        ("tessera-repl-clojure", "(def directoryTestValue 41)", "(println (inc directoryTestValue)) (spit \"relative-marker\" \"ok\")"),
    ];
    for (spec, define, use_value) in cases {
        if !only.is_empty() && !only.split(',').any(|s| s == spec) { continue; }
        let _ = std::fs::remove_file(d.dir.join("relative-marker"));
        let _ = std::fs::remove_file(envdir.join(format!("{pid}.cwd")));
        let wait = |cell: Option<&str>| {
            let mut events = Vec::<Value>::new();
            wait_for(spec, 300, || {
                let a = d.rpc("kernel.attach", json!({"key": spec, "sub": 0}));
                events.extend(a["events"].as_array().unwrap().iter().map(|v| v["event"].clone()));
                assert!(!events.iter().any(|e| e["state"] == "dead"), "{spec}: {events:?}");
                events.iter().any(|e| match cell {
                    None => e["type"] == "status" && e["state"] == "idle",
                    Some(cell) => e["type"] == "done" && e["cell"] == cell,
                })
            });
            events
        };
        d.rpc("kernel.start", json!({"key": spec, "spec": spec, "cwd": d.dir, "pid": pid}));
        wait(None);
        d.rpc("kernel.execute", json!({"key": spec, "cell": "define", "code": define}));
        wait(Some("define"));
        std::fs::write(envdir.join(format!("{pid}.cwd")), dest.to_str().unwrap()).unwrap();
        d.rpc("kernel.sync", json!({"key": spec, "pid": pid, "cwd": dest}));
        d.rpc("kernel.execute", json!({"key": spec, "cell": "use", "code": use_value}));
        let events = wait(Some("use"));
        let done = events.iter().find(|e| e["type"] == "done" && e["cell"] == "use").unwrap();
        assert_eq!(done["status"], "ok", "{spec}: {events:?}");
        assert_eq!(done["directory_mode"], "fixed", "{spec}: {events:?}");
        assert_eq!(done["cwd_after"], d.dir.to_str().unwrap(), "{spec}: {events:?}");
        assert!(done["directory_warning"].as_str().unwrap().contains(dest.to_str().unwrap()));
        let output: String = events.iter().filter(|e| e["type"] == "output" && e["cell"] == "use").filter_map(|e| e["output"]["text"].as_str()).collect();
        assert!(output.contains("42"), "{spec}: {events:?}");
        assert_eq!(std::fs::read_to_string(d.dir.join("relative-marker")).unwrap(), "ok");
        assert!(!dest.join("relative-marker").exists());
        assert_eq!(std::fs::read_to_string(envdir.join(format!("{pid}.cwd"))).unwrap(), dest.to_str().unwrap());
        d.rpc("kernel.stop", json!({"key": spec}));
        eprintln!("{spec}: retained variables and real cwd without overwriting shared directory");
    }
}
