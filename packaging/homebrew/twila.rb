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
  version "0.1.0-alpha.1"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-aarch64-apple-darwin.tar.gz"
      sha256 "a8961405af9c38a43e50d850df6e239f766ed15366c824ac02e067daca290973"
    end
    on_intel do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-x86_64-apple-darwin.tar.gz"
      sha256 "83db5a266815a482ff962e1171865f1edbc3da55cdacb25d13d77fb8906bf1ed"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "305a59bebd8fcd75cb8899757c2439967c77371a9e12c11f5c031cb62bd7c714"
    end
    on_intel do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "a3a0d099c33dd4a096ea20177417a17b0c22fd0e9c13e27de10a1f7858ba83ef"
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
