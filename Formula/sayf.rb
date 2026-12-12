class Sayf < Formula
  desc "Terminal utilities for packages, files, search and system monitoring"
  homepage "https://github.com/JustAkhiraa/Sayf"
  version "0.3.1"
  depends_on :macos

  on_arm do
    url "https://github.com/JustAkhiraa/Sayf/releases/download/v0.3.1/sayf-0.3.1-macos-arm64.zip"
    sha256 "e1263db76dedd5eb487032bc222fd3c14e6560966ede5e6f87203b29de2ef21c"
  end

  on_intel do
    url "https://github.com/JustAkhiraa/Sayf/releases/download/v0.3.1/sayf-0.3.1-macos-x86_64.zip"
    sha256 "dc68c53daabfe1862f0c427550fb10872a6ca388fd36e429a6998fbf5a8ef4ed"
  end

  def install
    bin.install "sf", "sayf"
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/sf --version")
  end
end
