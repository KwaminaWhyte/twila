# Homebrew formula for Twila. It lives in the tap KwaminaWhyte/homebrew-twila
# as Formula/twila.rb:
#
#   brew install kwaminawhyte/twila/twila
#
# Each release updates `version` and the four sha256 lines: the release
# workflow prints them, and SHA256SUMS has them.
class Twila < Formula
  desc "One language for native mobile apps and games"
  homepage "https://twila.dev"
  version "0.1.0-alpha.6"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-aarch64-apple-darwin.tar.gz"
      sha256 "039858744556bdb8ac29a2b1125607dd76c8ff5bca56267d157621f4d1a5a045"
    end
    on_intel do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-x86_64-apple-darwin.tar.gz"
      sha256 "60ad3b7e7fafbf54625a674722de5d1ae31fca28e8a6422959a0b6b7a9052dea"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "81b280d28edf10a2f6fd8aad7fe410c675170db8ba867e3ecd2cbcbb64a2d818"
    end
    on_intel do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "346d8cc80f31201389a5a112f9a50302cd7fa7bc93ae38baa4a42a51ea222a26"
    end
  end

  def install
    bin.install "bin/twila"
    # `twila` finds its host sources and dev hosts in ../share/twila.
    pkgshare.install Dir["share/twila/*"]
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/twila --version")
    (testpath/"counter.twl").write <<~TWL
      app Counter {
        state count = 0

        view {
          Button("Tapped {count} times") { count += 1 }
        }
      }

      test "tapping counts" {
        let counter = launch(Counter())
        counter.tap("Tapped 0 times")
        counter.waitFor(text: "Tapped 1 times")
      }
    TWL
    system bin/"twila", "check", testpath/"counter.twl"
    system bin/"twila", "test", testpath/"counter.twl"
  end
end
