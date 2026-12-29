import type { Agent } from "./use-agent.js";

const sessionLabel = {
  creating: "세션 여는 중", ready: "입력 대기", busy: "응답 중", closing: "세션 닫는 중",
  uncertain: "연결 확인 필요", failed: "세션 오류", closed: "종료됨", lost: "연결 끊김",
};

/** One short line on the connection and the session, for a status bar. */
export const agentState = (agent: Pick<Agent, "connection" | "loading" | "session" | "agent">): string =>
  agent.connection === "reconnecting" ? "서버 재연결 중"
    : agent.connection === "disconnected" ? "서버 연결 끊김"
    : agent.loading ? "연결 중"
    : agent.session ? sessionLabel[agent.session.status]
    : agent.agent ? "대화 준비" : "에이전트 없음";
