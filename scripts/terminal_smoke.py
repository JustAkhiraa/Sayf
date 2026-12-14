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
                width = 2 if unicodedata.east_asian_width(char) in ['W', 'F'] else 1
                # A wide glyph overwrites the next cell even if a previous frame
                # displayed narrow characters there.
                if width == 2 and self.x + 1 < 100:
                    self.rows[self.y][self.x + 1] = ' '
                self.x += width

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
        env.update(SAYF_NO_UPDATE='1', HOME=str(root), TERM='xterm-256color', COLORTERM='truecolor', XDG_CONFIG_HOME=str(root / 'config'), PATH=str(root / 'bin'), SAYF_TEST_LOG=str(root / 'commands.log'))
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
        # Keep Esc separate from an Alt+key chord.
        if data == b'\x1b':
            time.sleep(0.13)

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
    send(b'\x1bOP')
    expect('Guide 1/4')
    send(b'\r')
    expect('Guide 2/4')
    expect('Trouver et lire un fichier')
    send(b'\x1b')
    expect('Mettre à jour')
    send(b'5')
    expect('Chemin du fichier')
    send(b'\x0b')
    expect('[x] Ctrl+K Couleur')
    send(b'sample.rs\r')
    expect('fn main()')
    send(b'/needle\r')
    expect('1/2 occurrences')
    send(b'n')
    expect('2/2 occurrences')
    send(b'N')
    expect('1/2 occurrences')
    send(b'\x1b')
    expect('Mettre à jour')
    # Click the fourth menu item (file listing), using SGR mouse coordinates.
    send(b'\x1b[<0;4;9M')
    expect('Chemin du dossier')
    send(b'\r')
    expect('sample.rs')
    send(b'/sample')
    expect('Filtrer par nom')
    send(b'\r')
    expect('Filtre · 1')
    send(b's')
    expect('Taille')
    send(b'b')
    expect('Favori ajouté')
    send(b'B')
    expect('★ /')
    send(b'\r')
    expect('fn main()')
    send(b'\x1b')
    expect('sample.rs')
    send(b'\x1b')
    expect('Mettre à jour')
    send(b'6')
    expect('Texte simple')
    send(b'needle[1]\r')
    expect('sample.rs:6:')
    send(b'\r')
    expect('Ligne trouvée 6')
    expect('3 │ // contexte')
    expect('6 │ // needle[1]')
    send(b'\x1b')
    expect('sample.rs:6:')
    send(b'\x1b')
    expect('Mot ou motif à chercher')
    expect('needle[1]')
    send(b'\x05')
    expect('Expression régulière')
    send(b'\r')
    expect('regex.txt:1:needle1')
    send(b'\x1b')
    expect('needle[1]')
    send(b'\x14rs')
    expect('Extension · rs')
    send(b'\r')
    expect('Aucun résultat')
    send(b'\x1b')
    expect('Mot ou motif à chercher')
    send(b'\x1b')
    expect('Mettre à jour')
    send(b'2')
    expect('Installer · Catalogue')
    expect('0 cochées')
    send(b'\x1b[19~')
    expect('0 cochées')
    send(b'paint.net')
    expect('paint.net')
    send(b'\x15artcraft')
    expect('PhotoCraft')
    send(b'\x1bOS')
    expect('Noms des paquets')
    send(b'ripgrep\r')
    expect('Vérifier les commandes')
    send(b'3')
    expect('[O] Simuler')
    send(b'o')
    expect('Simulation · aucune modification')
    expect('➜ 1/1')
    send(b'\x1b')
    expect('Vérifier les commandes')
    expect('[O] Simuler')
    send(b'3')
    expect('[O] Exécuter')
    send(b'o')
    expect('Retour au Cockpit')
    expect('1/1')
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
    expect('Mémoire')
    send(b'f')
    expect('CPU/RAM')
    send(b'f')
    expect('[F] Disques')
    send(b'f')
    expect('[F] Réseau')
    send(b' ')
    expect('en pause')
    send(b' ')
    # Ratatui emits only changed cells; "en " may be unchanged.
    expect('direct')
    send(b'\x1b')
    expect('Mettre à jour')
    send(b'8')
    expect('Mode FR · off')
    send(b'g')
    expect('Mode guidé · actif')
    send(b't')
    expect('Thèmes · aperçu')
    expect('Tous (20)')
    send(b'\t')
    expect('Sombre (9)')
    send(b'\t')
    expect('Clair (7)')
    send(b'\ts')
    expect('Tri · A–Z')
    expect('Contraste (4)')
    expect('Contraste fort')
    send(b'\x1b')
    expect('Thème · Obsidienne')
    send(b't')
    expect('Thèmes · aperçu')
    send(b'\x1b[D')
    expect('Contraste (4)')
    send(b'\x1b[B\x1b[B\r')
    expect('Thème · Monochrome')
    send(b'v')
    expect('Mode FR · mixte')
    send(b'1')
    expect('[1] Paquets · —')
    send(b'1')
    expect('[1] Paquets · ✓')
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

def favorites(expect, send):
    expect('Mettre à jour')
    send(b'\x1bOQ')
    expect('Favoris enregistrés')
    expect('sample.rs')
    send(b'\r')
    expect('fn main()')
    send(b'\x1b')
    expect('Favoris enregistrés')
    send(b'b')
    expect('Favori retiré')
    send(b'\r')
    expect('sample.rs')
    send(b'\x1b')
    expect('Favoris enregistrés')
    send(b'\x1b')
    expect('Mettre à jour')
    send(b'q')


def mac_cockpit(expect, send):
    expect('Mettre à jour')
    send(b'1')
    expect('4 [ ] Détails')
    send(b'o')
    expect('Retour au Cockpit')
    expect('Terminé')
    expect('Déjà à jour')
    expect('git  1.0 → 2.0')
    expect('12MB libérés')
    expect('Aucun changement signalé')
    expect('4/4')
    send(b'\r')
    expect('Mettre à jour')
    send(b'1')
    expect('Vérifier les commandes')
    send(b'12')
    expect('1 [ ] Mac App Store')
    expect('2 [ ] Nettoyage')
    send(b'o')
    expect('Retour au Cockpit')
    expect('2/2')
    send(b'\r')
    expect('Mettre à jour')
    send(b'q')


def mac_failure(expect, send):
    expect('Mettre à jour')
    send(b'1')
    expect('Vérifier les commandes')
    send(b'o')
    expect('Retour au Cockpit')
    expect('Échec')
    expect('Error: test offline')
    expect('Ignoré')
    send(b'\r')
    expect('Mettre à jour')
    send(b'q')


def mac_updates(root):
    brew = root / 'bin' / 'brew'
    brew.write_text("""#!/bin/sh
echo "$1" >> "$SAYF_TEST_LOG"
case "$1" in
 update) echo '==> Updating Homebrew...' >&2; echo 'Already up-to-date.' ;;
 upgrade) echo '==> Upgrading git'; echo '  1.0 -> 2.0' ;;
 cleanup) echo '==> This operation has freed approximately 12MB of disk space.' ;;
 *) exit 5 ;;
esac
""")
    mas = root / 'bin' / 'mas'
    mas.write_text('#!/bin/sh\necho "mas $1" >> "$SAYF_TEST_LOG"\n')
    mas.chmod(0o755)
    log = root / 'commands.log'
    run_session(root, [], mac_cockpit)
    assert log.read_text().splitlines() == ['update', 'upgrade', 'cleanup', 'mas upgrade', 'update', 'upgrade']
    run_session(root, ['u'], lambda expect, send: expect('Terminé'))
    run_session(root, ['u', '--verbose'], lambda expect, send: expect('Updating Homebrew...'))
    brew.write_text('#!/bin/sh\necho "Error: test offline" >&2\nexit 1\n')
    before = log.read_text()
    run_session(root, [], mac_failure)
    assert log.read_text() == before


def debian_prompt(expect, send):
    expect('Mettre à jour')
    send(b'1')
    expect('4 [ ] Détails')
    send(b'o')
    expect('2  mises à jour disponibles')
    expect('Retrait prévu')
    expect('2  à mettre à jour')
    expect('Confirmer ? [O/n]')
    send(b'o\r')
    expect('Redémarrage signalé')
    expect('Déjà à jour')
    expect('Retour au Cockpit')
    send(b'\r')
    expect('Mettre à jour')
    send(b'q')


def debian_updates(root):
    fake = root / 'bin' / 'nala'
    original = fake.read_text()
    fake.write_text("""#!/bin/sh
case "$1" in
 update) echo '2 paquets peuvent être mis à jour.' ;;
 upgrade)
    echo 'Auto-Suppression en cours'
    echo 'Paquet: Version: Taille:'
    echo 'example 1.0 4 KB'
    echo
    echo 'Résumé'
    echo 'Mettre à niveau  2 Paquets'
    printf 'Confirmer ? [O/n] '
    read -r answer
    [ "$answer" = o ] || exit 1
    echo 'Configuration : example (2.0)'
    echo 'Avis : Redémarrage recommandé'
    ;;
 *) exit 2 ;;
esac
""")
    flatpak = root / 'bin' / 'flatpak'
    flatpak.write_text('#!/bin/sh\necho "Nothing to do."\n')
    flatpak.chmod(0o755)
    run_session(root, [], debian_prompt)
    fake.write_text(original)
    flatpak.unlink()


def design(expect, send):
    expect('Mettre à jour')
    send(b'?')
    expect('Aide · cet écran')
    send(b'\x1b')
    expect('Action sélectionnée')
    send(b'd')
    expect('Démo · aucune installation')
    send(b' \r ')
    expect('1 choix')
    send(b'\x1b')
    expect('Mettre à jour')
    send(b',')
    expect('Apparence · aperçu')
    send(b'1234\r')
    expect('Entretenir')
    send(b'7')
    expect('Mémoire')
    send(b'l')
    expect('Moniteur · disposition')
    send(b'2+s\r')
    expect('CPU')
    send(b' 2')
    expect('en pause')
    send(b'\x1b[D')
    expect('RAM')
    send(b'\x1b')
    expect('Mémoire')
    send(b'y')
    expect('Aperçu privé')
    send(b'\x1b')
    expect('en pause')
    send(b' ')
    send(b'c')
    expect('Cœurs')
    send(b'\x1b')
    expect('Mémoire')
    send(b'\x1b')
    expect('Entretenir')
    send(b',')
    expect('Apparence · aperçu')
    send(b'12234\r')
    expect('Mettre à jour')
    send(b'8t')
    expect('Thèmes · aperçu')
    send(b'c')
    expect('Comparaison')
    send(b'\x1b')
    expect('Thèmes · aperçu')
    send(b'\x1b')
    expect('Mode FR')
    send(b'\x1b')
    expect('Mettre à jour')
    send(b'2')
    expect('0 cochées')
    send(b'vlc ')
    expect('1 cochée')
    send(b'\x1b[15~')
    expect('Importer')
    send(b'\r')
    expect('dans la liste')
    send(b'\r')
    expect('doublons')
    send(b'\x1a')
    expect('Dernier import annulé')
    send(b'\x1b')
    expect('Mettre à jour')
    send(b'q')


def new_cockpit(expect, send):
    expect('Mettre à jour')
    send(b',')
    expect('Tableau de bord')
    send(b'8\r')
    expect('Dernières opérations')
    send(b',')
    expect('Lecture guidée')
    send(b'9\r')
    expect('Étape suivante')
    send(b',')
    expect('Lecture guidée')
    send(b'89\r')
    expect('Mettre à jour')
    send(b'2')
    expect('0 cochées')
    send(b'vlc ')
    expect('1 cochée')
    send(b'\x18')
    expect('RETRAIT')
    expect('détectées')
    send(b'\x1b')
    expect('sélection retrouvée')
    expect('1 cochée')
    send(b'\x12')
    expect('Suggestions')
    send(b'\x1b')
    expect('Mettre à jour')
    send(b'q')


def recover_home(root):
    home = root / 'recover'
    config = home / 'config' / 'sayf' / 'config.toml'
    config.parent.mkdir(parents=True)
    config.write_text('lang="fr"\n[interface]\nsimple=true\nreading=true\ndashboard=true\n'
                      '[modules]\npkg=false\nsys=false\n')

    def exercise(expect, send):
        expect('Entretenir · désactivé')
        expect('8  Paramètres')
        expect('[0] Menu complet')
        send(b'2')
        expect('› [1] Paquets · —')
        send(b'\x1b')
        expect('Installer · désactivé')
        send(b'0')
        expect('Moniteur système · désactivé')
        expect('Dernières opérations')
        send(b'q')

    def reopen(expect, send):
        expect('Mettre à jour · désactivé')
        expect('Moniteur système')
        send(b'7')
        expect('› [4] Moniteur système · —')
        send(b'\r')
        expect('[4] Moniteur système · ✓')
        send(b'\x1b')
        expect('Installer · désactivé')
        send(b'q')

    run_session(home, [], exercise)
    run_session(home, [], reopen)


def reset_settings(root):
    home = root / 'reset'
    config = home / 'config' / 'sayf' / 'config.toml'
    config.parent.mkdir(parents=True)
    initial = ('theme="parchment"\nfavorites=["/example"]\n[interface]\nsimple=true\n'
               'reading=true\n[modules]\npkg=false\nsys=false\n')
    config.write_text(initial)

    def exercise(expect, send):
        expect('[,] Apparence et lecture')
        # Click the visible label, not just its comma.
        send(b'\x1b[<0;72;2M')
        expect('[R] Rétablir les réglages par défaut')
        send(b'r')
        expect('Affichage seul')
        send(b'2')
        expect('[Entrée] Confirmer')
        send(b'\x1b')
        expect('Apparence · aperçu')
        assert config.read_text() == initial
        send(b'r1\r')
        expect('✓ Réglages par défaut rétablis')
        expect('Mettre à jour · désactivé')
        expect('Moniteur système · désactivé')
        send(b'8')
        expect('[R] Rétablir les réglages par défaut')
        send(b'r')
        expect('Tous les réglages du Cockpit')
        send(b'2\r')
        expect('✓ Réglages par défaut rétablis')
        send(b'8')
        expect('[1] Paquets · ✓')
        expect('[4] Moniteur système · ✓')
        expect('Thème · Obsidienne')
        send(b'\x1b')
        expect('Mettre à jour')
        send(b'q')

    run_session(home, [], exercise)
    assert '/example' in config.read_text()


def text_tools(expect, send):
    expect('Édition')
    send(b'hello world\rhello')
    send(b'\x06')
    expect('Chercher')
    send(b'world\r')
    expect('Suivant')
    send(b'\x12')
    expect('Remplacer tout')
    send(b'hello\r')
    expect('Entrée confirme')
    send(b'bonjour\r')
    expect('2 remplacement')
    send(b'\x1a')
    expect('hello world')
    send(b'\x19')
    expect('bonjour world')
    send(b'\x07')
    expect('Ligne  ')
    send(b'2\r')
    expect('L2')
    send(b'\x13')
    expect('Enregistré')
    send(b'\x1b')


def editing(expect, send):
    expect('Édition')
    send(b'hello')
    send(b'\x13')
    expect('Enregistré')
    send(b'!')
    send(b'\x1b')
    expect('abandonner')
    send(b'\x1b')


def usage(expect, send):
    expect('Taille logique')
    expect('sample.rs')
    send(b'a')
    expect('Blocs alloués')
    send(b'sr')
    expect('sample.rs')
    send(b'\x1b')


def apt_preview(root):
    # The real resolver runs in simulation only, using the existing package indexes.
    import subprocess
    if Path('/usr/bin/apt-get').is_file() and os.environ.get('GITHUB_ACTIONS'):
        env = dict(os.environ, PATH='/usr/bin:/bin', HOME=str(root),
                   XDG_CONFIG_HOME=str(root / 'config'), SAYF_NO_UPDATE='1')
        env.pop('SAYF_DEBIAN_BACKEND', None)
        preview = subprocess.run([str(BINARY), 'plan'], text=True, capture_output=True,
                                 env=env, timeout=60, check=False)
        assert preview.returncode == 0, (preview.stderr, preview.stdout[-1000:])
        assert 'Plan APT' in preview.stdout and '--no-remove' in preview.stdout


def localized_reading(root):
    # The French flow is covered in new_cockpit. Exercise every other locale
    # against the checked-in labels in a fresh configuration.
    table = Path(__file__).resolve().parents[1] / 'src' / 'locales.txt'
    labels = {row.split('|')[0]: row.split('|') for row in table.read_text(encoding='utf-8').splitlines()
              if row and not row.startswith('#')}
    for column, lang in enumerate(['en', 'es', 'de', 'it', 'ar', 'ru', 'pt', 'zh', 'ja']):
        home = root / lang
        (home / 'bin').mkdir(parents=True)
        config = home / 'config' / 'sayf' / 'config.toml'
        config.parent.mkdir(parents=True)
        config.write_text(f'lang="{lang}"\n')

        def exercise(expect, send):
            def check(key):
                expect(labels[key][column])
            check('Update')
            send(b',')
            check('Dashboard')
            check('Guided reading · calm and spacious')
            send(b'9\r')
            check('Next step')
            check('Maintain')
            check('Explore')
            send(b',')
            check('Appearance · preview')
            send(b'98\r')
            check('Recent operations')
            send(b'q')

        run_session(home, [], exercise)
        assert 'dashboard = true' in config.read_text()


with tempfile.TemporaryDirectory(prefix='sayf-terminal-') as directory:
    root = Path(directory)
    (root / 'bin').mkdir()
    (root / 'sample.rs').write_text('fn main() {}\n\n// contexte needle\n\n\n// needle[1]\n')
    (root / 'z-regex.txt').write_text('needle1\n')
    for manager in ['brew', 'nala', 'paru', 'pacman', 'nix', 'dnf5']:
        path = root / 'bin' / manager
        path.write_text('#!/bin/sh\nprintf "%s\\n" "$@" >> "$SAYF_TEST_LOG"\nexit 0\n')
        path.chmod(0o755)
    if sys.platform == 'darwin':
        mac_updates(root)
        path = root / 'bin' / 'brew'
        path.write_text('#!/bin/sh\nprintf "%s\\n" "$@" >> "$SAYF_TEST_LOG"\nexit 0\n')
    if sys.platform.startswith('linux') and Path('/etc/debian_version').exists():
        debian_updates(root)
        apt_preview(root)
    run_session(root, [], cockpit)
    arguments = (root / 'commands.log').read_text()
    assert arguments.count('ripgrep') == 1, 'Cancelled removal was executed'
    config = (root / 'config' / 'sayf' / 'config.toml').read_text()
    assert 'guided = true' in config
    assert 'theme = "mono"' in config
    run_session(root, [], favorites)
    assert (root / 'sample.rs').exists(), 'Removing a favorite deleted the file'
    run_session(root, ['s', '--interval', '250'], standalone)
    (root / 'sayf-apps.toml').write_text('version = 1\napps = ["vlc", "firefox", "paintnet"]\n')
    run_session(root, [], design)
    run_session(root, ['e', 'note.txt'], editing)
    assert (root / 'note.txt').read_text() == 'hello'
    run_session(root, ['e','more.txt'], text_tools)
    assert (root / 'more.txt').read_text() == 'bonjour world\nbonjour'
    run_session(root, ['du'], usage)
    run_session(root, [], new_cockpit)
    recover_home(root)
    reset_settings(root)
    localized_reading(root)
    import subprocess
    subprocess.run([sys.executable, str(Path(__file__).with_name('test_maintenance.py')), str(BINARY)], check=True)
    print('Terminal OK: files, mouse, search, guide, favorites, themes, packages, system pause, terminal restoration.')
