//! 로컬 Workbench 서버를 찾고, 띄우고, 확인하고, 부르는 클라이언트 쪽 생명주기. 서버 구현(저장·HTTP·MCP)에 의존하지
//! 않으므로 서버를 내장하지 않는 앱도 쓸 수 있다. 서버 쪽은 `workbench-host`가 같은 잠금·안내 파일·신원을 공유한다.

pub mod calls;
pub mod client;
pub mod descriptor;
pub mod ensure;
pub mod identity;
pub mod lock;
pub mod stop;
