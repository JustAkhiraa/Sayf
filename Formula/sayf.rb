class Sayf < Formula
  desc "Terminal utilities for packages, files, search and system monitoring"
  homepage "https://github.com/JustAkhiraa/Sayf"
  url "https://github.com/JustAkhiraa/Sayf.git",
      using: :git,
      revision: "a106e12ac80cd114f424031399f2f5ec38ea526f"
  version "0.1.0"

  depends_on "rust" => :build
  depends_on :macos

  def install
    system "cargo", "install", *std_cargo_args
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/sf --version")
    assert_equal shell_output("#{bin}/sf --version"), shell_output("#{bin}/sayf --version")
  end
end
