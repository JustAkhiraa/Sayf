#!/usr/bin/env python3
"""Build a Homebrew formula from the two macOS release archives."""
import argparse
import hashlib
from pathlib import Path
import re


def generate(repository: str, tag: str, directory: Path) -> str:
    if re.fullmatch(r"[A-Za-z0-9._-]+/[A-Za-z0-9._-]+", repository) is None:
        raise ValueError("Expected a GitHub owner/repository.")
    if re.fullmatch(r"v\d+\.\d+\.\d+", tag) is None:
        raise ValueError("Expected a stable version tag (vX.Y.Z).")
    version = tag[1:]
    homepage = f"https://github.com/{repository}"
    archive_base = f"{homepage}/releases/download/{tag}"
    stanzas = []
    for condition, arch in (("on_arm", "arm64"), ("on_intel", "x86_64")):
        name = f"sayf-{version}-macos-{arch}.zip"
        digest = hashlib.sha256((directory / name).read_bytes()).hexdigest()
        stanzas.append(f'''  {condition} do
    url "{archive_base}/{name}"
    sha256 "{digest}"
  end''')
    downloads = "\n\n".join(stanzas)
    return f'''class Sayf < Formula
  desc "Terminal utilities for packages, files, search and system monitoring"
  homepage "{homepage}"
  version "{version}"
  depends_on :macos

{downloads}

  def install
    bin.install "sf", "sayf"
  end

  test do
    assert_match version.to_s, shell_output("#{{bin}}/sf --version")
  end
end
'''


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("repository")
    parser.add_argument("tag")
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    (args.directory / "sayf.rb").write_text(
        generate(args.repository, args.tag, args.directory), encoding="utf-8"
    )
