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
  version "0.1.0-alpha.10"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-aarch64-apple-darwin.tar.gz"
      sha256 "8d20f32f60747af2901814df346c330e44ffc34ff79e7a5a858de6bd9210c7ca"
    end
    on_intel do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-x86_64-apple-darwin.tar.gz"
      sha256 "78c15354a377255cce9265784b36ad542a7cec911bdc29f34f54ea0ce61fe50b"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "ada70df77c695fb8c3ab4b51ec77ddf3a7cedcaa8fc8675f6a9781283210c963"
    end
    on_intel do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "ab75db3bd7260fc7836ab890909bb5914641604f389bd7fc3ada53f49d1c5fa5"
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
