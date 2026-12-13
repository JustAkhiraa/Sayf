"""Exercise the actual embedded installer with isolated binaries and offline archives."""
from pathlib import Path
import hashlib
import os
import platform
import shutil
import subprocess
import sys
import tempfile
import zipfile


def script(path, body):
    path.write_text("#!/bin/sh\nset -eu\n" + body + "\n")
    path.chmod(0o755)


def main():
    binary = Path(sys.argv[1]).resolve()
    target = {("Darwin", "arm64"): "macos-arm64", ("Darwin", "x86_64"): "macos-x86_64",
              ("Linux", "x86_64"): "linux-x86_64"}[(platform.system(), platform.machine())]
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        dest = root / ".local/share/sayf/bin"
        dest.mkdir(parents=True)
        sf = dest / "sf"
        shutil.copy(binary, sf)
        (dest / "sayf").symlink_to("sf")
        (dest / ".sayf-managed").touch()
        env = dict(os.environ, HOME=folder, PATH=f"{root}:/usr/bin:/bin",
                   XDG_CONFIG_HOME=str(root / "config"))
        env.pop("SAYF_NO_UPDATE", None)
        env.pop("SAYF_DEBIAN_BACKEND", None)
        def run(*args, **settings):
            return subprocess.run([sf, *args], env=dict(env, **settings), capture_output=True,
                                  text=True, timeout=25)

        script(root / "curl", '''for arg in "$@"; do case "$arg" in
          https://*) source="$HOME/URLNAME";;
        esac; done
        echo "fetch" >> "$HOME/downloads"
        cp "$source" "$arg"'''.replace("URLNAME", "$"+"{arg##*/}"))
        for tool in ["brew", "mas", "nala", "apt-get", "flatpak", "sudo", "dpkg-query"]:
            script(root / tool, 'echo "$@" >> "$HOME/commands"')
        version = run("--version").stdout.split()[-1]
        new = "999.0.0"
        archive = root / f"sayf-{new}-{target}.zip"
        with zipfile.ZipFile(archive, "w") as zipped:
            zipped.writestr(archive.stem + "/sf", f"#!/bin/sh\necho sayf {new}\n")
        sums = root / "SHA256SUMS"
        sums.write_text(f"{'0'*64}  {archive.name}\n")
        assert "sf self-update" in run("u", "--dry-run").stdout
        assert not (root / "commands").exists()
        assert run("u", SAYF_NO_UPDATE="1").returncode == 0
        assert run("i", "ripgrep").returncode == 0
        assert not (root / "downloads").exists()
        result = run("u")
        assert result.returncode != 0 and "SHA-256" in result.stderr, result
        assert run("--version").stdout.strip() == f"sayf {version}"
        sums.write_text(f"{hashlib.sha256(archive.read_bytes()).hexdigest()}  {archive.name}\n")
        result = run("u")
        assert result.returncode == 0, result
        assert run("--version").stdout.strip() == f"sayf {new}"
        assert (dest / ".sayf-managed").read_text().strip() == new
        print("Maintenance OK · simulation, opt-out, failed checksum, automatic upgrade.")


if __name__ == "__main__":
    main()
