# Investigating a window that disappeared

Check both directories for the time of the incident.

* Ben writes native fatal signal reports under `~/.local/state/benos/crashes/` or `$BEN_CRASH_DIR`. Look for `tessera-*.json` and `tesserad-*.json`. These contain the executable, Unix time in seconds, signal and stack frames. A daemon launched as `tessera daemon` has the same executable name as the window. Use the exact matching build when resolving frame offsets with addr2line.
* Tessera keeps the latest 64 incident files under `$XDG_STATE_HOME/tessera/crashes/` (default `~/.local/state/tessera/crashes/`). Match `timestamp_ms` in milliseconds and the process or session identifiers. The reporter build is the executable size, modification time in nanoseconds and inode. A session identifier can be empty if attachment never completed.

A session `unexpected-eof` or `read-error` means the connection closed without a final protocol message. This can also happen when a remote connection drops. Look for a corresponding `child-exit` from the launcher, a native report or a system journal entry. A `scope` result belongs to systemd-run. The launcher can collect status only while it is alive and owns the child. A signal handled by Ben can appear as a normal exit code of 128 plus the signal number. Check the native report before inferring a signal from an exit code alone.

A daemon `run-error` can indicate a startup failure such as a socket that cannot be bound. A window `event-loop-exit` records a nonzero return from the UI. Normal shell exits and session transfers do not generate incidents. A force kill cannot run an in-process signal handler.

Incident files omit commands, terminal buffers, host names and raw errors. Review any native stack report for private paths before sharing.
