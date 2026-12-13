"""Integration suite for disposable GitHub-hosted runners only."""
from pathlib import Path
import os
import platform
import statistics
import subprocess
import time

system = platform.system()
sf = str(Path('target/release', 'sf.exe' if system == 'Windows' else 'sf').resolve())
env = dict(os.environ, SAYF_NO_UPDATE='1')
if env.get('GITHUB_ACTIONS') != 'true' or env.get('RUNNER_ENVIRONMENT') != 'github-hosted':
    raise SystemExit('Only for temporary GitHub-hosted runners.')


def run(*cmd, check=True, yes=False):
    print('>', *cmd, flush=True)
    p = subprocess.run(cmd, input=b'y\n' if yes else b'', env=env, timeout=360,
                       stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    if check and p.returncode:
        print(p.stdout.decode(errors='replace')[-1300:])
        p.check_returncode()
    return p


def interrupted_transfer():
    """Cut an HTTP response, then check the next CLI process requests only the missing bytes."""
    from hashlib import sha256
    from http.server import BaseHTTPRequestHandler, HTTPServer
    from threading import Thread
    import tempfile

    payload = b'sayf' * 8192
    offset = 4096
    digest = sha256(payload).hexdigest()
    requests = []

    class Archive(BaseHTTPRequestHandler):
        def do_GET(self):
            requests.append(self.headers.get('Range'))
            resume = len(requests) > 1
            self.send_response(206 if resume else 200)
            if resume:
                self.send_header('Content-Range', f'bytes {offset}-{len(payload)-1}/{len(payload)}')
            self.send_header('Content-Length', str(len(payload) - (offset if resume else 0)))
            self.end_headers()
            self.wfile.write(payload[offset:] if resume else payload[:offset])
            self.close_connection = True

    with tempfile.TemporaryDirectory() as folder, HTTPServer(('127.0.0.1', 0), Archive) as server:
        root = Path(folder)
        uri = f'http://127.0.0.1:{server.server_port}/sample.deb'
        apt = root / 'apt-get'
        apt.write_text(f'''#!/bin/sh
[ "$1" = "--print-uris" ] || exit 1
echo "'{uri}' sample.deb {len(payload)} SHA256:{digest}"
''')
        apt.chmod(0o700)
        settings = dict(env, PATH=folder + os.pathsep + env['PATH'], SAYF_NO_HISTORY='1',
                        NO_PROXY='127.0.0.1', no_proxy='127.0.0.1', XDG_CONFIG_HOME=folder)
        dest = root / 'cache'
        target = dest / 'sample.deb'
        part = dest / f'.{digest}.part'
        cmd = [sf, 'fetch', 'sample', '--directory', str(dest)]
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            def attempt():
                return subprocess.run(cmd, env=settings, timeout=30, umask=0o002)
            if attempt().returncode == 0 or target.exists() or part.read_bytes() != payload[:offset]:
                raise RuntimeError('The interrupted transfer did not retain exactly the partial data')
            attempt().check_returncode()
            if requests != [None, f'bytes={offset}-'] or part.exists() or target.read_bytes() != payload:
                raise RuntimeError(f'Unexpected resume or final archive, range headers {requests!r}')
            attempt().check_returncode()
            if len(requests) != 2:
                raise RuntimeError('Verified archive downloaded twice')
            print('HTTP range resume and verified cache hit OK', flush=True)
        finally:
            server.shutdown()
            thread.join()


def check_state(wanted):
    if system == 'Linux':
        present = run('dpkg-query', '-W', '-f=${db:Status-Status}', package, check=False).stdout == b'installed'
    elif system == 'Darwin':
        present = bool(run('brew', 'list', '--versions', package, check=False).stdout.strip())
    else:
        p = run('winget', 'list', '--exact', '--id', package, '--source', 'winget',
                '--accept-source-agreements', '--disable-interactivity', check=False)
        if p.returncode not in (0, 0x8A150014):
            print(p.stdout.decode(errors='replace')[-800:])
            p.check_returncode()
        present = p.returncode == 0
    if present != wanted:
        raise RuntimeError(f'{package}: expected installed={wanted}, found {present}')


package = 'sharkdp.hyperfine' if system == 'Windows' else 'hello'
run(sf, '--version')
check_state(False)
run(sf, 'i', package, '--dry-run')
check_state(False)
tests = {'Sayf': [sf, 'i', package]}
if system == 'Linux':
    import tempfile
    interrupted_transfer()
    with tempfile.TemporaryDirectory() as folder:
        run(sf,'fetch','hello','sl','--fast','--directory',folder)
        if len(list(Path(folder).glob('*.deb'))) != 2:
            raise RuntimeError('Expected two verified archives')
        run(sf,'fetch','hello','sl','--directory',folder)
        check_state(False)
    # Warm the signed archive cache equally for all three installers.
    run('sudo', 'apt-get', '-y', '--download-only', 'install', package)
    tests['APT'] = ['sudo', 'apt-get', '-y', 'install', package]
    tests['Nala'] = ['sudo', 'nala', 'install', '-y', package]
samples = {name: [] for name in tests}
for i in range(len(tests)):
    names = list(tests)
    for name in names[i:] + names[:i]:
        check_state(False)
        start = time.monotonic()
        run(*tests[name], yes=True)
        elapsed = time.monotonic() - start
        check_state(True)
        samples[name].append(elapsed)
        run(sf, 'rm', package, '--dry-run')
        check_state(True)
        run(sf, 'rm', package, yes=True)
        check_state(False)

with open(env['GITHUB_STEP_SUMMARY'], 'a', encoding='utf-8') as summary:
    for name, times in samples.items():
        msg = f'{system} · {package} · {name} · {len(times)} essai(s) · médiane {statistics.median(times):.3f} s · {times}'
        print(msg, flush=True)
        print('-', msg, file=summary)
