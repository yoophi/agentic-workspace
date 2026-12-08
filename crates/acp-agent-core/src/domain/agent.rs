use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentOptionDescriptor {
    pub id: String,
    pub label: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentDescriptor {
    pub id: String,
    pub label: String,
    pub command: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub runtime_version: Option<String>,
    #[serde(default)]
    pub models: Vec<AgentOptionDescriptor>,
    #[serde(default)]
    pub efforts: Vec<AgentOptionDescriptor>,
    #[serde(default)]
    pub context_sizes: Vec<AgentOptionDescriptor>,
}

/// provider 계정 식별 정보. provider가 주지 않는 값은 `None`이다.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentAccount {
    pub email: Option<String>,
    pub plan: Option<String>,
    pub organization: Option<String>,
}

/// 사용량 한도 창 하나(`label`은 "5h"·"weekly" 등). `resets_at`은 RFC3339.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentUsageWindow {
    pub label: String,
    pub used_percent: Option<f64>,
    pub resets_at: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentUsage {
    pub account: Option<AgentAccount>,
    pub windows: Vec<AgentUsageWindow>,
}
