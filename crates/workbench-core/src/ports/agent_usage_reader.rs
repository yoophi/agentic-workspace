//! agent별 계정·사용량 조회 포트. 운영은 provider CLI에 묻고, 테스트는 stub을 넣는다.

use acp_agent_core::domain::agent::AgentUsage;

pub trait AgentUsageReader: Send + Sync {
    /// `None`은 이 agent가 계정·사용량을 줄 수 없다는 뜻이다.
    fn agent_usage(&self, agent_id: &str) -> Option<AgentUsage>;
}

/// provider CLI가 공개한 조회를 쓰는 운영 구현(결과는 acp-agent-core가 잠깐 캐시한다).
pub struct CliAgentUsageReader;

impl AgentUsageReader for CliAgentUsageReader {
    fn agent_usage(&self, agent_id: &str) -> Option<AgentUsage> {
        acp_agent_core::infrastructure::agent_usage::read_agent_usage(agent_id)
    }
}
