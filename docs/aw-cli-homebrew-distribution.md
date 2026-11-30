# Homebrew tap으로 AW CLI 배포하기

첫 배포는 기존 공개 tap인 `yoophi/homebrew-tap`에 `Formula/aw.rb`를 추가하는 방식으로 진행한다. Formula 하나가 AW 릴리스 태그의 소스를 받아 `aw`와 `aw-tui`를 함께 빌드한다. 배포 후 사용자 설치 명령은 `brew install yoophi/tap/aw`다. [기존 Rust formula](https://github.com/yoophi/homebrew-tap/blob/HEAD/Formula/diskmeter.rb) · [Homebrew tap 가이드](https://docs.brew.sh/How-to-Create-and-Maintain-a-Tap)

## 첫 릴리스 준비

1. 배포할 CLI 변경이 `main`에 포함되었는지 확인하고, 해당 커밋으로 AW 안정판 태그 `vYYYY.M.PATCH`를 발행한다. 같은 달의 다음 릴리스 번호를 사용한다. 이 태그는 데스크톱 릴리스 워크플로도 실행하므로 AW 릴리스 일정에 맞춘다. [AW 릴리스 워크플로](../.github/workflows/release-agentic-workbench.yml)
2. 아래 명령에서 `TAG`를 발행된 태그로 바꾼다. 내려받은 tarball의 SHA-256을 계산한다.
3. tap 저장소에 아래 formula를 추가한다. URL의 태그, `version`, `sha256`을 실제 값으로 채운다.

```sh
TAG='vYYYY.M.PATCH'
curl --fail --location --output aw-source.tar.gz \
  "https://github.com/yoophi/agentic-workspace/archive/refs/tags/${TAG}.tar.gz"
shasum -a 256 aw-source.tar.gz
```

## Formula 예시

```ruby
class Aw < Formula
  desc "Terminal client for Agentic Workbench"
  homepage "https://github.com/yoophi/agentic-workspace"
  url "https://github.com/yoophi/agentic-workspace/archive/refs/tags/vYYYY.M.PATCH.tar.gz"
  version "YYYY.M.PATCH"
  sha256 "REPLACE_WITH_ARCHIVE_SHA256"

  depends_on "rust" => :build

  def install
    system "cargo", "build", "--release", "--locked", "-p", "aw-cli", "-p", "aw-tui"
    bin.install "target/release/aw", "target/release/aw-tui"
  end

  def caveats
    "Start the AW server before opening a session. Set AW_SERVER_DESCRIPTOR to use a custom server.json."
  end

  test do
    assert_match "--resume", shell_output("#{bin}/aw --acp codex --help")
    assert_match "--descriptor", shell_output("#{bin}/aw-tui --help")
  end
end
```

## 설치 검증과 업데이트

tap의 변경 브랜치를 로컬 Homebrew tap에 체크아웃한 뒤 다음을 실행한다. `brew test`는 서버나 제공자 로그인 없이 설치된 바이너리를 검증한다. 기존 Cargo 설치본이 있다면 `type -a aw`로 경로 순서를 확인하거나 Homebrew 설치 경로를 직접 사용한다.

```sh
brew install --build-from-source yoophi/tap/aw
brew test yoophi/tap/aw
type -a aw
"$(brew --prefix yoophi/tap/aw)/bin/aw" --acp codex --help
```

tap PR 병합 후 사용자는 `brew install yoophi/tap/aw`로 설치하고 `brew upgrade yoophi/tap/aw`로 갱신한다. 세션을 열려면 실행 중인 AW 서버와 사용할 에이전트의 인증이 필요하다. [AW TUI 실행 방법](workbench-tui.md)

다음 안정판부터는 tap 워크플로가 태그와 소스 체크섬을 읽고 formula 갱신 PR을 열도록 자동화할 수 있다. 첫 버전과 동일한 설치 테스트를 통과한 PR을 병합한다. [tap의 기존 업데이트 워크플로](https://github.com/yoophi/homebrew-tap/blob/HEAD/.github/workflows/update-td.yml)
