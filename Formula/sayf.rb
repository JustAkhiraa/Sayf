class Sayf < Formula
  desc "Terminal utilities for packages, files, search and system monitoring"
  homepage "https://github.com/JustAkhiraa/Sayf"
  version "0.3.2"
  depends_on :macos

  on_arm do
    url "https://github.com/JustAkhiraa/Sayf/releases/download/v0.3.2/sayf-0.3.2-macos-arm64.zip"
    sha256 "e0d70b9c192ef0a281a9334fcdbea1c0f92582ee70d236de0662d3bfbbffe47d"
  end

  on_intel do
    url "https://github.com/JustAkhiraa/Sayf/releases/download/v0.3.2/sayf-0.3.2-macos-x86_64.zip"
    sha256 "43c177482563604afad621356435e683b4e249676af5ba8276b0b40bef144b87"
  end

  def install
    bin.install "sf", "sayf"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/sf --version")
  end
end
