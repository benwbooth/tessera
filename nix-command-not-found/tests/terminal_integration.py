#!/usr/bin/env python3
"""Real PTY integration checks. Run: uv run python nix-command-not-found/tests/terminal_integration.py.
Uses deterministic nix/nix-locate fixtures, but actual Bash, Zsh, Tessh and TUI.
Pass --live to additionally query the real index and execute nixpkgs#hello.
"""
import errno
import fcntl
import json
import os
from pathlib import Path
import pty
import select
import shutil
import signal
import struct
import sys
import tempfile
import termios
import time

ROOT = Path(__file__).resolve().parents[2]
HANDLER = ROOT / 'target/debug/nix-command-not-found'
TESSH = ROOT / 'target/debug/tessh'

class Session:
    def __init__(self, argv, env):
        self.pid, self.fd = pty.fork()
        if self.pid == 0:
            os.execvpe(argv[0], argv, env)
        fcntl.ioctl(self.fd, termios.TIOCSWINSZ, struct.pack('HHHH', 30, 120, 0, 0))
        self.output = b''
    def send(self, text):
        os.write(self.fd, text.replace("\n", "\r").encode() if isinstance(text, str) else text)
    def until(self, text, timeout=25):
        needle = text.encode()
        end = time.monotonic() + timeout
        while needle not in self.output:
            if time.monotonic() > end:
                raise AssertionError(f'timed out waiting for {text!r}: {self.output[-3500:]!r}')
            if select.select([self.fd], [], [], .1)[0]:
                try:
                    data = os.read(self.fd, 65536)
                except OSError as e:
                    if e.errno == errno.EIO:
                        raise AssertionError(f'child exited: {self.output[-3500:]!r}') from e
                    raise
                if not data:
                    raise AssertionError(f'child exited: {self.output[-3500:]!r}')
                self.output += data
        # Do not let a later check match old output.
        self.output = self.output[self.output.index(needle) + len(needle):]
    def close(self):
        try:
            os.kill(self.pid, signal.SIGKILL)
        except ProcessLookupError:
            pass
        try:
            os.waitpid(self.pid, 0)
        except ChildProcessError:
            pass
        os.close(self.fd)

def fixture(path, code):
    path.write_text(f'#!{sys.executable}\n' + code)
    path.chmod(0o755)

def assert_run(run, package, output, command, args):
    # New form: nix run --impure --expr <expr> selected -- ARGS,
    # where <expr> selects the matching output and overrides mainProgram.
    assert run[0] == 'run', run
    assert run[1] == '--impure', run
    assert run[2] == '--expr', run
    expr = run[3]
    assert f'"{package}"' in expr, run
    assert f'"{output}"' in expr, run
    assert f'"{command}"' in expr, run
    assert 'mainProgram' in expr, run
    assert run[4] == 'selected', run
    assert run[5] == '--', run
    assert run[6:] == args, run

def check_shell(shell, tmp):
    work = tmp / shell
    work.mkdir()
    bindir = work / 'bin'
    bindir.mkdir()
    # (Tessh's picker is linked in: no handler program on its PATH.)
    if shell != 'tessh':
        (bindir / HANDLER.name).symlink_to(HANDLER)
    fixture(bindir / 'nix-locate', '''import json, os, sys
with open(os.environ['LOOKUP_LOG'], 'a') as f: f.write(json.dumps(sys.argv[1:]) + '\\n')
print('z-provider.out\\na-provider.out\\na-provider.bin\\n(reverse.out)')
''')
    fixture(bindir / 'nix', '''import json, os, sys
with open(os.environ['RUN_LOG'], 'a') as f: f.write(json.dumps(sys.argv[1:]) + '\\n')
if os.environ.get('READ_INPUT') == '1':
    open(os.environ['INPUT_LOG'], 'w').write(sys.stdin.read())
print('RAN_FIXTURE')
sys.exit(23)
''')
    env = dict(os.environ, PATH=f'{bindir}:{os.environ["PATH"]}', TERM='xterm-256color',
               XDG_CONFIG_HOME=str(work / 'config'), XDG_STATE_HOME=str(work / 'state'),
               RUN_LOG=str(work / 'runs'), LOOKUP_LOG=str(work / 'lookups'), INPUT_LOG=str(work / 'input'),
               TESSH_DIRENV='0', PS1='READY> ', PROMPT='READY> ')
    argv = {'bash': [shutil.which('bash'), '--noprofile', '--norc', '-i'],
            'zsh': [shutil.which('zsh'), '-dfi'], 'tessh': [str(TESSH), '-i']}[shell]
    s = Session(argv, env)
    try:
        if shell != 'tessh':
            hook = ROOT / 'nix-command-not-found/shell' / ('bash.sh' if shell == 'bash' else 'zsh.zsh')
            s.send(f'source {hook}\n')
            s.until('READY> ')
        else:
            # Tessh draws its prompt after terminal probes (~6s in a bare PTY).
            # Sending before it is ready loses the first Enter keypress.
            s.until('Type a command', timeout=20)
        # Shell expansion plus exact argv preservation, including empty strings.
        s.send("rare-cmd 'two words' '' '$literal' '; touch NEVER' --flag; echo STATUS:$?\n")
        s.until('choose package')
        s.send('z-provider')
        s.until('choose package › z-provider')
        s.send('\r')
        s.until('STATUS:23')
        runs = lambda: [json.loads(line) for line in (work / 'runs').read_text().splitlines()]
        assert_run(runs()[-1], 'z-provider', 'out', 'rare-cmd', ['two words', '', '$literal', '; touch NEVER', '--flag'])
        # Last-selected is first on the next invocation, without typing a filter.
        s.send('rare-cmd again; echo STATUS:$?\n')
        s.until('choose package')
        s.send('\r')
        s.until('STATUS:23')
        assert_run(runs()[-1], 'z-provider', 'out', 'rare-cmd', ['again'])
        # Ctrl-R forgets this command and returns to alphabetical order.
        s.send('rare-cmd reset; echo STATUS:$?\n')
        s.until('choose package')
        s.send('\x12')
        s.until('choose package')
        s.send('\r')
        s.until('STATUS:23')
        assert_run(runs()[-1], 'a-provider', 'bin', 'rare-cmd', ['reset'])
        # The selector reads /dev/tty while command stdin/stdout are redirected.
        # Separate sends: the second line must be typed after the next prompt
        # is ready, not pasted with the first (tessh preserves typeahead, but
        # the file completion for /tmp/... is slow pasted at once).
        s.send("export READ_INPUT=1\n")
        if shell == 'tessh':
            s.until('Type a command', timeout=20)
            # (A relative name: no file-completion popup mid-line.)
            s.send(f"cd {work}\n")
            s.until('Type a command', timeout=20)
            s.send("echo payload | rare-cmd piped > out; echo STATUS:$?\n")
        else:
            s.until('READY> ')
            s.send(f"echo payload | rare-cmd piped > {work / 'output'}; echo STATUS:$?\n")
        s.until('choose package')
        s.send('\r')
        s.until('STATUS:23')
        assert (work / 'input').read_text() == 'payload\n'
        out_file = work / ('out' if shell == 'tessh' else 'output')
        assert out_file.read_text() == 'RAN_FIXTURE\n'
        s.send('export READ_INPUT=0\n')
        # Escape cancels without running nix; terminal canonical mode returns.
        before = len(runs())
        s.send('rare-cmd cancel; echo STATUS:$?\n')
        s.until('choose package')
        s.send('\x1b')
        s.until('STATUS:130')
        assert len(runs()) == before
        # CLI reset works from each shell.
        s.send('nix-command-not-found --reset rare-cmd; echo RESET:$?\n')
        s.until('RESET:0')
        state = json.loads((work / 'state/nix-command-not-found/history.json').read_text())
        assert 'rare-cmd' not in state, state
        lookup = json.loads((work / 'lookups').read_text().splitlines()[0])
        assert lookup[-1] == '/bin/rare-cmd' and '--whole-name' in lookup and '--at-root' in lookup
        print(f'{shell}: argv, exit status, MRU, reset, pipeline, redirection, cancellation passed', flush=True)
    finally:
        s.close()
    direct = Session([str(HANDLER), '--', 'rare-cmd'], env)
    try:
        direct.until('choose package')
        direct.send('no-such-provider')
        direct.until('No matching packages')
        direct.send('\x03')
        # (Drain what it still draws: its redraws can fill the pty, and a
        # writer that can't write doesn't get to read the Ctrl-C.)
        status = None
        end = time.monotonic() + 10
        while status is None and time.monotonic() < end:
            pid, st = os.waitpid(direct.pid, os.WNOHANG)
            if pid:
                status = st
                break
            if select.select([direct.fd], [], [], 0.05)[0]:
                try:
                    os.read(direct.fd, 65536)
                except OSError:
                    pass
        assert os.waitstatus_to_exitcode(status) == 130
        assert termios.tcgetattr(direct.fd)[3] & termios.ICANON
        assert termios.tcgetattr(direct.fd)[3] & termios.ECHO
    finally:
        direct.close()
    print(f'{shell}: Ctrl-C, empty filter and terminal restoration passed', flush=True)

def live(tmp):
    import subprocess
    env = dict(os.environ, XDG_STATE_HOME=str(tmp / 'live-state'), TERM='xterm-256color')
    s = Session([str(HANDLER), '--', 'hello', '--greeting=Live nix-index integration'], env)
    try:
        s.until('choose package', 60)
        s.send('hello')
        s.until('choose package hello')
        # Filtered candidates are alphabetical; haskellPackages.hello may precede
        # hello. Select exact hello with Down after inspecting provider order.
        providers = subprocess.check_output(['nix-locate', '--minimal', '--no-group', '--type', 'x', '--type', 's', '--whole-name', '--at-root', '/bin/hello'], text=True)
        attrs = sorted({line.rsplit('.', 1)[0] for line in providers.splitlines() if not line.startswith('(')})
        filtered = [p for p in attrs if 'hello' in p.lower()]
        for _ in range(filtered.index('hello')):
            s.send('\x1b[B')
        s.send('\r')
        s.until('Live nix-index integration', 120)
        print('live: real nix-index lookup → dropdown → nix run hello with original argument passed', flush=True)
    finally:
        s.close()
    # Secondary executables: xzcat lives in nixpkgs#xz (output .bin) whose
    # default program is xz. The handler must run xzcat itself.
    env2 = dict(os.environ, XDG_STATE_HOME=str(tmp / 'live-state2'), TERM='xterm-256color')
    s2 = Session([str(HANDLER), '--', 'xzcat', '--version'], env2)
    try:
        s2.until('choose package', 60)
        s2.send('xz\r')
        s2.until('XZ Utils', 120)
        print('live: secondary executable xzcat runs from nixpkgs#xz via mainProgram override', flush=True)
    finally:
        s2.close()

with tempfile.TemporaryDirectory(prefix='nix-cnf-test-') as tmp:
    tmp = Path(tmp)
    for shell in ['bash', 'zsh', 'tessh']:
        check_shell(shell, tmp)
    if '--live' in sys.argv:
        live(tmp)
