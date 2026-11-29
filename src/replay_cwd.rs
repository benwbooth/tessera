//! Observe a replayed program before it exits. Reading cwd after wait()
//! cannot work: /proc no longer has the program's directory then.
use std::io;
use std::process::{Command, Output};

#[cfg(not(target_os = "linux"))]
pub fn output(cmd: &mut Command, _language: &str, _cwd: &str, started: impl FnOnce(u32)) -> io::Result<(Output, Option<String>)> {
    let child = cmd.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn()?;
    started(child.id());
    child.wait_with_output().map(|o| (o, None))
}

#[cfg(target_os = "linux")]
pub fn output(cmd: &mut Command, language: &str, cwd: &str, started: impl FnOnce(u32)) -> io::Result<(Output, Option<String>)> {
    use std::collections::HashMap;
    use std::io::Read;
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    use std::process::{ExitStatus, Stdio};
    unsafe {
        cmd.pre_exec(|| {
            if libc::ptrace(libc::PTRACE_TRACEME, 0, 0, 0) == -1 { return Err(io::Error::last_os_error()); }
            Ok(())
        });
    }
    let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let root = child.id() as i32;
    started(child.id());
    let out = child.stdout.take().unwrap();
    let err = child.stderr.take().unwrap();
    let read = |mut pipe: Box<dyn Read + Send>| std::thread::spawn(move || {
        let mut bytes = Vec::new();
        pipe.read_to_end(&mut bytes).map(|_| bytes)
    });
    let stdout = read(Box::new(out));
    let stderr = read(Box::new(err));
    let mut tasks = HashMap::from([(root, 0usize)]);
    let mut candidates: HashMap<i32, (u8, usize, String)> = HashMap::new();
    let mut status = None;
    let options = libc::PTRACE_O_TRACEFORK | libc::PTRACE_O_TRACEVFORK | libc::PTRACE_O_TRACECLONE
        | libc::PTRACE_O_TRACEEXEC | libc::PTRACE_O_TRACEEXIT | libc::PTRACE_O_EXITKILL;
    let result = (|| -> io::Result<()> {
        let mut closing = false;
        let mut initial_trap = true;
        while !tasks.is_empty() {
            if status.is_some() && !closing {
                closing = true;
                // A compiler may have started a reusable server, or a program
                // may deliberately leave a detached child. Neither owns the
                // completed cell. Stop them briefly so they can be detached.
                for pid in tasks.keys() { unsafe { libc::kill(*pid, libc::SIGSTOP); } }
            }
            let mut st = 0;
            // Each replay runs on its own thread. Never reap a different
            // kernel's children (or the daemon's PTYs).
            let pid = unsafe { libc::waitpid(-1, &mut st, libc::__WALL | libc::__WNOTHREAD) };
            if pid < 0 {
                let e = io::Error::last_os_error();
                if e.kind() == io::ErrorKind::Interrupted { continue; }
                if e.raw_os_error() == Some(libc::ECHILD) { break; }
                return Err(e);
            }
            if libc::WIFEXITED(st) || libc::WIFSIGNALED(st) {
                tasks.remove(&pid);
                if pid == root { status = Some(ExitStatus::from_raw(st)); }
                continue;
            }
            if !libc::WIFSTOPPED(st) { continue; }
            unsafe { libc::ptrace(libc::PTRACE_SETOPTIONS, pid, 0, options); }
            let event = st >> 16;
            if matches!(event, libc::PTRACE_EVENT_FORK | libc::PTRACE_EVENT_VFORK | libc::PTRACE_EVENT_CLONE) {
                let mut next: libc::c_ulong = 0;
                if unsafe { libc::ptrace(libc::PTRACE_GETEVENTMSG, pid, 0, &mut next) } != -1 {
                    tasks.insert(next as i32, tasks.get(&pid).copied().unwrap_or(0) + 1);
                }
            } else if event == libc::PTRACE_EVENT_EXEC {
                let mut former: libc::c_ulong = 0;
                unsafe { libc::ptrace(libc::PTRACE_GETEVENTMSG, pid, 0, &mut former); }
                if former as i32 != pid && former != 0 { tasks.remove(&(former as i32)); }
                candidates.remove(&pid);
            } else if event == libc::PTRACE_EVENT_EXIT {
                let process = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
                let leader = process.lines().find_map(|s| s.strip_prefix("Tgid:")).and_then(|s| s.trim().parse::<i32>().ok());
                if leader == Some(pid) {
                    let exe = std::fs::read_link(format!("/proc/{pid}/exe")).unwrap_or_default();
                    let args = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
                    let rank = runtime_rank(language, &exe, &args, cwd);
                    let dir = crate::procinfo::cwd(pid as u32);
                    if std::env::var_os("TESSERA_CWD_DEBUG").is_some() {
                        eprintln!("cwd observer {language}: {} rank={rank} depth={} cwd={dir}", exe.display(), tasks.get(&pid).copied().unwrap_or(0));
                    }
                    if rank > 0 && !dir.is_empty() {
                        candidates.insert(pid, (rank, tasks.get(&pid).copied().unwrap_or(0), dir));
                    }
                }
            }
            if closing {
                unsafe { libc::kill(pid, libc::SIGCONT); libc::ptrace(libc::PTRACE_DETACH, pid, 0, 0); }
                tasks.remove(&pid);
                continue;
            }
            let sig = libc::WSTOPSIG(st);
            let first = initial_trap && pid == root && sig == libc::SIGTRAP;
            if first { initial_trap = false; }
            let deliver = if event != 0 || first || sig == libc::SIGSTOP { 0 } else { sig };
            unsafe { libc::ptrace(libc::PTRACE_CONT, pid, 0, deliver); }
        }
        Ok(())
    })();
    if result.is_err() {
        for pid in tasks.keys() { unsafe { libc::kill(*pid, libc::SIGKILL); libc::ptrace(libc::PTRACE_CONT, *pid, 0, 0); } }
        while unsafe { libc::waitpid(-1, std::ptr::null_mut(), libc::__WALL | libc::__WNOTHREAD) } > 0 {}
    }
    result?;
    let best = candidates.values().map(|(rank, depth, _)| (*rank, std::cmp::Reverse(*depth))).max();
    let mut dirs = candidates.values().filter(|(rank, depth, _)| Some((*rank, std::cmp::Reverse(*depth))) == best).map(|(_, _, dir)| dir);
    let report = dirs.next().filter(|first| dirs.all(|dir| dir == *first)).cloned();
    Ok((Output {
        status: status.ok_or_else(|| io::Error::other("The replay process did not report an exit status"))?,
        stdout: stdout.join().map_err(|_| io::Error::other("stdout reader stopped"))??,
        stderr: stderr.join().map_err(|_| io::Error::other("stderr reader stopped"))??,
    }, report))
}

#[cfg(target_os = "linux")]
fn runtime_rank(lang: &str, exe: &std::path::Path, args: &[u8], _cwd: &str) -> u8 {
    let name = exe.file_name().and_then(|s| s.to_str()).unwrap_or("").trim_start_matches('.').trim_end_matches("-wrapped");
    let arg = |value: &str| args.split(|b| *b == 0).any(|a| a == value.as_bytes());
    match lang {
        "swift" if name == "swift-frontend" || name.starts_with("swift") && arg("-interpret") => 8,
        "dart" if name == "dartvm" || name == "dartaotruntime" => 8,
        "dart" if name == "dart" && !arg("run") => 7,
        "forth" if name.starts_with("gforth") => 8,
        "lean" if name == "lean" => 8,
        "luau" if name == "luau" => 8,
        "koto" if name == "koto" => 8,
        "nim" if name == "nim" => 8,
        "koka" if name == "_main" => 8,
        "gleam" if name == "beam.smp" && arg("app:main(), halt().") => 8,
        "c-sharp" if name.starts_with("dotnet-script") => 8,
        "c-sharp" if name == "dotnet" && {
            let mut argv = args.split(|b| *b == 0).skip(1);
            let first = argv.next().unwrap_or_default();
            let target = if first == b"exec" { argv.next().unwrap_or_default() } else { first };
            target.ends_with(b"/app.dll") || target.ends_with(b".csx")
        } => 8,
        "crystal" if name.starts_with("crystal-run-") => 6,
        "d" if name.strip_prefix("snippet-").is_some_and(|suffix| !suffix.is_empty() && suffix.chars().all(|c| c.is_ascii_hexdigit())) => 6,
        "hare" if name.ends_with(".bin") && exe.to_string_lossy().contains("/.cache/hare/") => 6,
        "v" if name.ends_with(".exe") => 6,
        "amber" if matches!(name, "bash" | "sh") && !String::from_utf8_lossy(args).contains("TESSERA_END") => 8,
        _ => 0,
    }.max(if name == "snippet" { 6 } else { 0 })
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::os::unix::process::{CommandExt, ExitStatusExt};

    fn run(code: &str) -> (Output, Option<String>) {
        output(Command::new("/bin/sh").args(["-c", code]).current_dir("/").process_group(0), "amber", "/", |_| {}).unwrap()
    }

    #[test]
    fn reports_directory_even_on_failure() {
        let (out, dir) = run("cd /tmp; printf retained; exit 7");
        assert_eq!(out.status.code(), Some(7));
        assert_eq!(out.stdout, b"retained");
        assert_eq!(dir.as_deref(), Some("/tmp"));
    }

    #[test]
    fn child_directory_does_not_replace_parent_directory() {
        let (out, dir) = run("(cd /tmp; pwd); pwd");
        assert!(out.status.success());
        assert_eq!(dir.as_deref(), Some("/"));
    }

    #[test]
    fn delivers_program_signals() {
        let (out, _) = run("ulimit -c 0; kill -TRAP $$; echo should-not-run");
        assert_eq!(out.status.signal(), Some(libc::SIGTRAP));
        assert!(out.stdout.is_empty());
    }

    #[test]
    fn detached_child_does_not_hold_cell_open() {
        let t = std::time::Instant::now();
        let (out, dir) = run("sleep 30 </dev/null >/dev/null 2>&1 & echo $!; cd /tmp");
        let pid: i32 = String::from_utf8(out.stdout).unwrap().trim().parse().unwrap();
        let alive = unsafe { libc::kill(pid, 0) } == 0;
        unsafe { libc::kill(pid, libc::SIGKILL); }
        assert!(alive);
        assert!(t.elapsed().as_secs() < 10);
        assert_eq!(dir.as_deref(), Some("/tmp"));
    }

    #[test]
    fn concurrent_observers_keep_their_own_children() {
        let handles: Vec<_> = (0..8).map(|i| std::thread::spawn(move || {
            let (out, dir) = run(&format!("cd /tmp; sleep 0.05; exit {i}"));
            assert_eq!(out.status.code(), Some(i));
            assert_eq!(dir.as_deref(), Some("/tmp"));
        })).collect();
        for handle in handles { handle.join().unwrap(); }
    }
}
