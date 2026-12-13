class Sayf < Formula
  desc "Terminal utilities for packages, files, search and system monitoring"
  homepage "https://github.com/JustAkhiraa/Sayf"
  version "0.4.0"
  depends_on :macos

  on_arm do
    url "https://github.com/JustAkhiraa/Sayf/releases/download/v0.4.0/sayf-0.4.0-macos-arm64.zip"
    sha256 "c05d84f84733be4866f7d5bbe8bdf17ed4a7c102019274a315bc9e590a4afc1d"
  end

  on_intel do
    url "https://github.com/JustAkhiraa/Sayf/releases/download/v0.4.0/sayf-0.4.0-macos-x86_64.zip"
    sha256 "354e370c6fac4cd57a22d0c1317219ad894c8cb442b16291ea2e85984960f2b0"
  end

  def install
    bin.install "sf", "sayf"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/sf --version")
  end
end
