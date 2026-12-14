class Sayf < Formula
  desc "Terminal utilities for packages, files, search and system monitoring"
  homepage "https://github.com/JustAkhiraa/Sayf"
  version "0.5.1"
  depends_on :macos

  on_arm do
    url "https://github.com/JustAkhiraa/Sayf/releases/download/v0.5.1/sayf-0.5.1-macos-arm64.zip"
    sha256 "59d47339d63b5fbde55b2570c5d1353cd672182bbd068f7d67e695968f76e751"
  end

  on_intel do
    url "https://github.com/JustAkhiraa/Sayf/releases/download/v0.5.1/sayf-0.5.1-macos-x86_64.zip"
    sha256 "745f5854b6866bd14e50ef8bcfef467ae7f58ec28bd1f44f76e136ec841798c9"
  end

  def install
    bin.install "sf", "sayf"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/sf --version")
  end
end
