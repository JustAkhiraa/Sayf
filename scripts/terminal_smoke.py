#!/usr/bin/env python3
"""Exercise the real terminal UI with isolated, harmless package managers (POSIX)."""
import codecs
import unicodedata
import errno
import fcntl
import os
from pathlib import Path
import pty
import re
import select
import signal
import struct
import sys
import tempfile
import termios
import time

BINARY = Path(sys.argv[1] if len(sys.argv) > 1 else 'target/debug/sf').resolve()
ANSI = re.compile(rb'\x1b\[[0-?]*[ -/]*[@-~]')


class Screen:
    """Minimal VT screen for the cursor operations emitted by Crossterm/Ratatui."""
    def __init__(self):
        self.rows = [[' '] * 100 for _ in range(30)]
        self.x = self.y = 0
        self.pending = ''
        self.decoder = codecs.getincrementaldecoder('utf-8')('replace')

    def feed(self, data):
        self.pending += self.decoder.decode(data)
        while self.pending:
            if self.pending[0] == '\x1b':
                match = re.match(r'\x1b\[([0-?]*)([ -/]*)([@-~])', self.pending)
                if match:
                    raw, _, command = match.groups()
                    private = raw.startswith('?')
                    values = [int(value) if value else 0 for value in raw.lstrip('?').split(';')]
                    first = values[0] or 1
                    if command in 'Hf':
                        self.y = max(0, min(29, first - 1))
                        self.x = max(0, min(99, (values[1] if len(values) > 1 and values[1] else 1) - 1))
                    elif command == 'G': self.x = min(99, first - 1)
                    elif command == 'A': self.y = max(0, self.y - first)
                    elif command == 'B': self.y = min(29, self.y + first)
                    elif command == 'C': self.x = min(99, self.x + first)
                    elif command == 'D': self.x = max(0, self.x - first)
                    elif command == 'J' and values[0] in [2, 3]: self.rows = [[' '] * 100 for _ in range(30)]
                    elif command == 'K':
                        begin = 0 if values[0] in [1, 2] else self.x
                        end = self.x + 1 if values[0] == 1 else 100
                        self.rows[self.y][begin:end] = [' '] * (end - begin)
                    elif private and command in 'hl' and 1049 in values:
                        self.rows = [[' '] * 100 for _ in range(30)]
                        self.x = self.y = 0
                    self.pending = self.pending[match.end():]
                    continue
                if len(self.pending) < 2 or self.pending.startswith('\x1b['): return
                self.pending = self.pending[2:]
                continue
            char, self.pending = self.pending[0], self.pending[1:]
            if char == '\r': self.x = 0
            elif char == '\n':
                self.y += 1
                if self.y >= 30:
                    self.rows.pop(0); self.rows.append([' '] * 100); self.y = 29
            elif char == '\b': self.x = max(0, self.x - 1)
            elif char == '\t': self.x = min(99, (self.x // 8 + 1) * 8)
            elif ord(char) >= 32:
                if unicodedata.combining(char):
                    self.rows[self.y][max(0, self.x - 1)] += char
                    continue
                if self.x >= 100:
                    self.x = 0; self.y = min(29, self.y + 1)
                self.rows[self.y][self.x] = char
                self.x += 2 if unicodedata.east_asian_width(char) in ['W', 'F'] else 1

    def text(self):
        return '\n'.join(''.join(row) for row in self.rows)


def run_session(root, args, exercise):
    gate_read, gate_write = os.pipe()
    pid, fd = pty.fork()
    if pid == 0:
        os.close(gate_write)
        os.read(gate_read, 1)
        os.close(gate_read)
        os.chdir(root)
        env = os.environ.copy()
        env.update(TERM='xterm-256color', COLORTERM='truecolor', XDG_CONFIG_HOME=str(root / 'config'), PATH=str(root / 'bin'), SAYF_TEST_LOG=str(root / 'commands.log'))
        os.execve(BINARY, [str(BINARY), *args], env)
    os.close(gate_read)
    original = termios.tcgetattr(fd)
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack('HHHH', 30, 100, 0, 0))
    os.write(gate_write, b'1')
    os.close(gate_write)
    transcript = bytearray()
    screen = Screen()
    reaped = False

    def expect(marker, timeout=10):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            text = screen.text()
            if ''.join(marker.split()) in ''.join(text.split()):
                return
            if select.select([fd], [], [], 0.1)[0]:
                try:
                    data = os.read(fd, 65536)
                except OSError as error:
                    if error.errno == errno.EIO:
                        break
                    raise
                if not data:
                    break
                transcript.extend(data)
                screen.feed(data)
        raise AssertionError(f'Expected {marker!r}; terminal tail: {ANSI.sub(b"", bytes(transcript[-6000:])).decode("utf-8", "replace")}')

    def send(data):
        os.write(fd, data)

    try:
        exercise(expect, send)
        deadline = time.monotonic() + 5
        while time.monotonic() < deadline:
            waited, status = os.waitpid(pid, os.WNOHANG)
            if waited:
                reaped = True
                assert os.waitstatus_to_exitcode(status) == 0, status
                assert termios.tcgetattr(fd) == original, 'Terminal settings were not restored'
                return
            # Drain writes while waiting for the terminal guard to finish.
            if select.select([fd], [], [], 0.05)[0]:
                try:
                    os.read(fd, 65536)
                except OSError as error:
                    if error.errno != errno.EIO:
                        raise
        raise AssertionError('The UI did not exit')
    finally:
        if not reaped:
            try:
                os.kill(pid, signal.SIGTERM)
            except ProcessLookupError:
                pass
            os.waitpid(pid, 0)
        os.close(fd)


def cockpit(expect, send):
    expect('Mettre à jour')
    send(b'5')
    expect('Chemin du fichier')
    send(b'\x0b')
    expect('[x] ^K Couleur')
    send(b'sample.rs\r')
    expect('fn main()')
    send(b'\x1b')
    expect('Mettre à jour')
    # Click the fourth menu item (file listing), using SGR mouse coordinates.
    send(b'\x1b[<0;4;7M')
    expect('Chemin du dossier')
    send(b'\r')
    expect('sample.rs')
    send(b'\x1b[B\x1b[B\r')
    expect('fn main()')
    send(b'\x1b')
    expect('sample.rs')
    send(b'\x1b')
    expect('Mettre à jour')
    send(b'6')
    expect('Expression régulière')
    send(b'needle\r')
    expect('sample.rs:2:')
    send(b'\r')
    expect('2 │ // needle')
    send(b'\x1b')
    expect('sample.rs:2:')
    send(b'\x1b')
    expect('Mettre à jour')
    send(b'2')
    expect('Noms des paquets')
    send(b'ripgrep\r')
    expect('Vérifier les commandes')
    send(b'o')
    expect('Opération terminée')
    send(b'\r')
    expect('Mettre à jour')
    send(b'3')
    expect('Noms des paquets')
    send(b'ripgrep\r')
    expect('Vérifier les commandes')
    send(b'\x1b')
    expect('Mettre à jour')
    send(b'7')
    expect('CPU')
    send(b' ')
    expect('en pause')
    send(b' ')
    # Ratatui emits only changed cells; "en " may be unchanged.
    expect('direct')
    send(b'\x1b')
    expect('Mettre à jour')
    send(b'8')
    expect('Mode FR · off')
    send(b'v')
    expect('Mode FR · mixte')
    send(b'1')
    expect('pkg · —')
    send(b'1')
    expect('pkg · ✓')
    send(b'l')
    expect('Español')
    send(b'\x1b[B\r')
    expect('Language · English')
    send(b'l')
    expect('Español')
    send(b'\x1b[A\r')
    expect('Langue · Français')
    send(b'\x1b')
    expect('Mettre à jour')
    send(b'q')


def standalone(expect, send):
    expect('CPU')
    send(b'\x03')


with tempfile.TemporaryDirectory(prefix='sayf-terminal-') as directory:
    root = Path(directory)
    (root / 'bin').mkdir()
    (root / 'sample.rs').write_text('fn main() {}\n// needle\n')
    for manager in ['brew', 'nala', 'paru', 'pacman', 'nix', 'dnf5']:
        path = root / 'bin' / manager
        path.write_text('#!/bin/sh\nprintf "%s\\n" "$@" >> "$SAYF_TEST_LOG"\nexit 0\n')
        path.chmod(0o755)
    run_session(root, [], cockpit)
    arguments = (root / 'commands.log').read_text()
    assert arguments.count('ripgrep') == 1, 'Cancelled removal was executed'
    run_session(root, ['s', '--interval', '250'], standalone)
    print('Terminal OK: files, mouse, search, package execution/cancellation, system pause, Ctrl+C, terminal restoration.')
