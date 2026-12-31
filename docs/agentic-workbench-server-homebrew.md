# 채팅 서버만 Homebrew로 배포하기

채팅만 붙이는 앱에는 AW 데스크톱 앱이 필요 없다. `agentic-workbench-server`만 설치하면 된다.

```sh
brew install yoophi/tap/agentic-workbench-server
```

앱이 필요할 때 서버를 띄우고, 연결한 앱과 진행 중인 작업이 없으면 서버가 스스로 꺼진다. `brew services`에 등록하지 않는다. AW 데스크톱 앱도 설치돼 있으면 채팅 앱은 데스크톱 앱 안의 서버를 먼저 쓴다. 데이터 디렉터리 하나에는 서버가 하나만 뜨므로 이미 떠 있는 서버가 있으면 거기에 연결한다.

## 새 버전 배포

서버는 데스크톱 앱과 따로 배포한다. 태그는 `server-vYYYY.M.PATCH`로 짓는다. 데스크톱 배포 작업은 `v20*` 태그에만 반응하므로 이 태그로는 실행되지 않는다.

1. `main`에서 태그를 만들어 푸시한다.
2. 소스 묶음의 SHA-256을 구한다.

   ```sh
   curl -fsSL https://github.com/yoophi/agentic-workspace/archive/refs/tags/server-vYYYY.M.PATCH.tar.gz | shasum -a 256
   ```

3. `yoophi/homebrew-tap`의 `Formula/agentic-workbench-server.rb`에서 `url`과 `sha256`을 바꾼다.
4. `brew install --build-from-source`, `brew test`, `brew audit --strict`가 통과하면 병합한다.

저장 형식 버전이 올라간 서버가 데이터를 바꾼 뒤에는 이전 버전 서버가 그 데이터를 열지 않는다. 저장 형식을 바꾸면 데스크톱 앱과 서버를 함께 배포한다.
