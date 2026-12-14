class Sayf < Formula
  desc "Terminal utilities for packages, files, search and system monitoring"
  homepage "https://github.com/JustAkhiraa/Sayf"
  version "0.5.0"
  depends_on :macos

  on_arm do
    url "https://github.com/JustAkhiraa/Sayf/releases/download/v0.5.0/sayf-0.5.0-macos-arm64.zip"
    sha256 "16ebca4f3f912fb4f833e10b26f31cd0edaad893dc191643478a2f9a8e84de79"
  end

  on_intel do
    url "https://github.com/JustAkhiraa/Sayf/releases/download/v0.5.0/sayf-0.5.0-macos-x86_64.zip"
    sha256 "e2cec524dd7aaf4ed5854bb2b6289c2d2d5ca2d8fefeb2167282d124da1d34ae"
  end

  def install
    bin.install "sf", "sayf"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/sf --version")
  end
end
