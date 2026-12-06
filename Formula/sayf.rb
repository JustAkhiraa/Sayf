class Sayf < Formula
  desc "Terminal utilities for packages, files, search and system monitoring"
  homepage "https://github.com/JustAkhiraa/Sayf"
  url "https://github.com/JustAkhiraa/Sayf.git",
      using: :git,
      revision: "89fc47ac6b73796ec3e4cd66d6b8cd1e778f949c"
  version "0.2.0"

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
