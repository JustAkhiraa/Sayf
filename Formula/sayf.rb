class Sayf < Formula
  desc "Terminal utilities for packages, files, search and system monitoring"
  homepage "https://github.com/JustAkhiraa/Sayf"
  version "0.3.3"
  depends_on :macos

  on_arm do
    url "https://github.com/JustAkhiraa/Sayf/releases/download/v0.3.3/sayf-0.3.3-macos-arm64.zip"
    sha256 "2979ffbef98ea2fac1f1166cef10f590beb8e64cc192ed9ed2b1c4ba594cb233"
  end

  on_intel do
    url "https://github.com/JustAkhiraa/Sayf/releases/download/v0.3.3/sayf-0.3.3-macos-x86_64.zip"
    sha256 "0e79cf83617364609e7c9cb853b0145bbea6439b5d260300da4d9b2ee91c3af9"
  end

  def install
    bin.install "sf", "sayf"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/sf --version")
  end
end
