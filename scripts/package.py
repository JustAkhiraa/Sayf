#!/usr/bin/env python3
"""Package the built native binaries and the source tree, without network access."""
import hashlib
import os
from pathlib import Path
import platform
import re
import zipfile

ROOT = Path(__file__).resolve().parents[1]
version = re.search(r'^version = "([^"]+)"', (ROOT / 'Cargo.toml').read_text(), re.M).group(1)
name = 'sayf-' + version
system = {'Darwin': 'macos', 'Linux': 'linux', 'Windows': 'windows'}.get(platform.system(), platform.system().lower())
platform_name = f'{system}-{platform.machine().lower()}'
suffix = '.exe' if system == 'windows' else ''
files = [ROOT / path for path in ['Cargo.toml', 'Cargo.lock', 'flake.nix', 'config.example.toml', 'README.md', 'AGENT.md', 'CLAUDE.md', 'RANGEMENT.md', 'docs/PROPOSITIONS_V0.2.md', 'docs/REFERENCES.md', 'docs/VALIDATION.md', 'docs/INTERFACE-0.4.md', 'docs/SUIVI.html', 'docs/GUIDE.html', '.gitignore', 'work/project-status.json']]
for directory in ['src', 'tests', 'scripts', '.github']:
    files.extend(path for path in (ROOT / directory).rglob('*') if path.is_file() and '__pycache__' not in path.parts)
for path in files:
    if not path.is_file(): raise SystemExit(f'Missing source file: {path}')
output = ROOT / 'dist'
output.mkdir(exist_ok=True)
archives = []
for native in [False, True]:
    prefix = f'{name}-{platform_name}' if native else name
    destination = output / (prefix + ('' if native else '-sources') + '.zip')
    temporary = destination.with_suffix('.zip.tmp')
    try:
        with zipfile.ZipFile(temporary, 'w', compression=zipfile.ZIP_DEFLATED, compresslevel=9) as archive:
            for path in sorted(files):
                archive.write(path, str(Path(prefix) / path.relative_to(ROOT)))
            if native:
                for binary in ['sf', 'sayf']:
                    path = ROOT / 'target/release' / (binary + suffix)
                    if not path.is_file(): raise SystemExit(f'Build the release binary first: {path}')
                    archive.write(path, str(Path(prefix) / (binary + suffix)))
        with zipfile.ZipFile(temporary) as archive:
            bad = archive.testzip()
            if bad: raise SystemExit(f'Archive verification failed: {bad}')
        os.replace(temporary, destination)
    finally:
        if temporary.exists(): temporary.unlink()
    archives.append(destination)
    print(destination.relative_to(ROOT), f'({destination.stat().st_size:,} bytes)')
checksums = ''.join(hashlib.sha256(path.read_bytes()).hexdigest() + '  ' + path.name + '\n' for path in archives)
(output / 'SHA256SUMS').write_text(checksums)
print('Archive integrity and SHA-256 checksums verified.')
