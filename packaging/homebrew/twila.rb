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
  version "0.1.0-alpha.3"
  license any_of: ["MIT", "Apache-2.0"]

  on_macos do
    on_arm do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-aarch64-apple-darwin.tar.gz"
      sha256 "8e8d062fb471bd7b66ed33939a1303f5159532dd176d338ba02db7acaeae0018"
    end
    on_intel do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-x86_64-apple-darwin.tar.gz"
      sha256 "270c6c6a26ae76353bb9df6bd2a820f00ea80542ad7648fc0acf29d514451081"
    end
  end

  on_linux do
    on_arm do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-aarch64-unknown-linux-gnu.tar.gz"
      sha256 "5cf180e754913f0608cdb2986316e407ae2f3f17c4def2b9da16d8d9429d1249"
    end
    on_intel do
      url "https://github.com/KwaminaWhyte/twila/releases/download/v#{version}/twila-x86_64-unknown-linux-gnu.tar.gz"
      sha256 "5ac72e90c533cd462522a002272c3f0ae217d0d5a106190f3641298ba1c3f6f2"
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
