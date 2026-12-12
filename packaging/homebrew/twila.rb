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
  version "0.1.0-alpha.4"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-aarch64-apple-darwin.tar.gz"
      sha256 "99a2780402128e85316d1d229d3b01b6bba0080e52690a281226749c16e3b0c4"
    end
    on_intel do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-x86_64-apple-darwin.tar.gz"
      sha256 "fd60390a95e27217a603e085f5becbccda8e81b9749f35be10224f410e5a5eb0"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "f946d5f54c4cef1a4445c44d4c3b06d1871cc5c4818b799a3f61758427dedefa"
    end
    on_intel do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "4848ad50c2dff6f0dd5ec0f375cdc455813584276191bf953ecc9c659839578c"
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
