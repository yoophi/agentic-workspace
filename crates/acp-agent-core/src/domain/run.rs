use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// 서버 내부의 명시적 시작 의도. Idle은 goal을 초기 프롬프트로 전송하지 않는다.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum SessionLaunchIntent {
    #[default]
    Prompt,
    Idle,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ResumePolicy {
    #[default]
    Fresh,
    ResumeIfAvailable,
    ResumeRequired,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PermissionMode {
    #[default]
    Default,
    Auto,
    ReadOnly,
    Plan,
    AcceptEdits,
    DangerouslySkipAllPermissions,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ContextSizePreset {
    #[default]
    Default,
    Medium,
    Large,
    XLarge,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentRunRequest {
    pub goal: String,
    pub agent_id: String,
    pub workspace_id: Option<String>,
    pub checkout_id: Option<String>,
    pub cwd: Option<String>,
    pub agent_command: Option<String>,
    /// 해석·병합 완료된 환경변수(globalEnv ⊕ profile.env). runner는 주입만 한다.
    #[serde(default)]
    pub agent_env: Option<std::collections::BTreeMap<String, String>>,
    /// ACP `session/new`에 전달할 run-scoped MCP 서버 목록.
    #[serde(default)]
    pub mcp_servers: Vec<AgentMcpServerConfig>,
    pub stdio_buffer_limit_mb: Option<usize>,
    pub auto_allow: Option<bool>,
    pub permission_mode: Option<PermissionMode>,
    pub model_id: Option<String>,
    pub effort_id: Option<String>,
    pub context_size: Option<ContextSizePreset>,
    pub run_id: Option<String>,
    pub resume_session_id: Option<String>,
    pub resume_policy: Option<ResumePolicy>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum AgentMcpServerConfig {
    Http {
        name: String,
        url: String,
        #[serde(default)]
        headers: Vec<AgentMcpHttpHeader>,
    },
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentMcpHttpHeader {
    pub name: String,
    pub value: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentRun {
    pub id: String,
    pub goal: String,
    pub agent_id: String,
}

impl AgentRun {
    pub fn new(goal: String, agent_id: String) -> Self {
        Self::with_id(Uuid::new_v4().to_string(), goal, agent_id)
    }

    pub fn with_id(id: String, goal: String, agent_id: String) -> Self {
        Self { id, goal, agent_id }
    }
}

#[cfg(test)]
mod tests {
    use super::AgentRunRequest;

    #[test]
    fn explicit_effort_uses_the_shared_camel_case_request_key() {
        let request = AgentRunRequest {
            goal: "inspect".into(),
            agent_id: "codex".into(),
            workspace_id: None,
            checkout_id: None,
            cwd: Some("/repo".into()),
            agent_command: None,
            agent_env: None,
            mcp_servers: Vec::new(),
            stdio_buffer_limit_mb: None,
            auto_allow: None,
            permission_mode: None,
            model_id: None,
            effort_id: Some("high".into()),
            context_size: None,
            run_id: None,
            resume_session_id: None,
            resume_policy: None,
        };

        let value = serde_json::to_value(request).expect("serialize run request");

        assert_eq!(value["effortId"], serde_json::json!("high"));
        assert!(value.get("effort_id").is_none());
    }
}
