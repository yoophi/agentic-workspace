//! agent별 계정·사용량 한도 조회. provider CLI가 공개한 조회만 쓴다 — 인증 파일·토큰을 직접 읽지 않고,
//! 대화나 유료 추론 요청을 만들지 않는다. Codex는 App Server의 `account/read`·`account/rateLimits/read`,
//! Claude는 CLI stream-json control request(`initialize`·`get_usage`, Agent SDK가 쓰는 것과 같다)다.
use crate::{
    domain::agent::{AgentAccount, AgentUsage, AgentUsageWindow},
    infrastructure::{
        acp::util::{enriched_path, resolve_program},
        codex_models::{app_server, receive, send},
    },
};
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    process::Stdio,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
};

type Cache = HashMap<String, (Instant, Option<AgentUsage>)>;
static CACHE: OnceLock<Mutex<Cache>> = OnceLock::new();

/// `None`은 "이 agent는 계정·사용량을 줄 수 없다"(미지원 agent, CLI 없음, 로그아웃, 조회 실패)이다.
pub fn read_agent_usage(agent_id: &str) -> Option<AgentUsage> {
    if !matches!(agent_id, "codex" | "claude-code") {
        return None;
    }
    let mut cache = CACHE.get_or_init(Default::default).lock().ok()?;
    if let Some((at, result)) = cache.get(agent_id) {
        // 한도 창까지 읽은 결과만 길게 둔다. 실패·부분 결과는 곧 다시 시도한다.
        let complete = result
            .as_ref()
            .is_some_and(|usage| !usage.windows.is_empty());
        if at.elapsed() < Duration::from_secs(if complete { 60 } else { 15 }) {
            return result.clone();
        }
    }
    let id = agent_id.to_owned();
    // 호출자의 Tokio runtime에 중첩하지 않는다(codex_models와 같다).
    let result = std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()?;
        runtime.block_on(async {
            let query = async {
                match id.as_str() {
                    "codex" => query_codex().await,
                    _ => query_claude().await,
                }
            };
            tokio::time::timeout(Duration::from_secs(30), query)
                .await
                .ok()?
                .ok()
        })
    })
    .join()
    .ok()
    .flatten();
    cache.insert(agent_id.to_owned(), (Instant::now(), result.clone()));
    result
}

async fn query_codex() -> Result<AgentUsage> {
    let (mut child, mut input, mut lines) = app_server().await?;
    let result = async {
        send(
            &mut input,
            json!({"id":2,"method":"account/read","params":{"refreshToken":false}}),
        )
        .await?;
        let account = receive(&mut lines, 2).await?;
        send(
            &mut input,
            json!({"id":3,"method":"account/rateLimits/read","params":null}),
        )
        .await?;
        // API key 계정은 한도 조회가 실패한다. 계정 정보만 돌려준다.
        let limits = receive(&mut lines, 3).await.unwrap_or(Value::Null);
        parse_codex(&account, &limits)
    }
    .await;
    let _ = child.kill().await;
    let _ = child.wait().await;
    result
}

async fn query_claude() -> Result<AgentUsage> {
    let mut child = Command::new(resolve_program("claude"))
        // 설정 소스를 비워 사용자의 hook·MCP 서버가 조회마다 실행되지 않게 한다.
        .args([
            "-p",
            "--input-format",
            "stream-json",
            "--output-format",
            "stream-json",
            "--verbose",
            "--no-session-persistence",
            "--setting-sources",
            "",
        ])
        .current_dir(std::env::temp_dir())
        .env("PATH", enriched_path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;
    let mut input = child.stdin.take().ok_or_else(|| anyhow!("missing stdin"))?;
    let mut lines = BufReader::new(
        child
            .stdout
            .take()
            .ok_or_else(|| anyhow!("missing stdout"))?,
    )
    .lines();
    let result = async {
        let mut responses = Vec::new();
        for subtype in ["initialize", "get_usage"] {
            send(
                &mut input,
                json!({"type":"control_request","request_id":subtype,"request":{"subtype":subtype}}),
            )
            .await?;
            responses.push(loop {
                let line = lines.next_line().await?;
                let line = line.ok_or_else(|| anyhow!("Claude usage process exited"))?;
                let value: Value = serde_json::from_str(&line)?;
                let response = &value["response"];
                if value["type"] == "control_response" && response["request_id"] == subtype {
                    // get_usage는 실험 기능이라 없는 CLI도 있다. 그때도 계정 정보는 돌려준다.
                    break response["response"].clone();
                }
            });
        }
        parse_claude(&responses[0], &responses[1])
    }
    .await;
    let _ = child.kill().await;
    let _ = child.wait().await;
    result
}

fn text(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|text| !text.is_empty())
        .map(Into::into)
}

fn usage(account: AgentAccount, windows: Vec<AgentUsageWindow>) -> Result<AgentUsage> {
    let account = (account != AgentAccount::default()).then_some(account);
    if account.is_none() && windows.is_empty() {
        bail!("provider returned no account or usage");
    }
    Ok(AgentUsage { account, windows })
}

fn parse_codex(account: &Value, limits: &Value) -> Result<AgentUsage> {
    let snapshot = &limits["rateLimits"];
    let info = &account["account"];
    let account = AgentAccount {
        email: text(&info["email"]),
        plan: text(&info["planType"]).or_else(|| text(&snapshot["planType"])),
        organization: text(&info["workspaceName"]),
    };
    let windows = ["primary", "secondary"]
        .iter()
        .filter_map(|key| {
            let window = snapshot[key].as_object()?;
            Some(AgentUsageWindow {
                label: match window.get("windowDurationMins").and_then(Value::as_i64) {
                    Some(10080) => "weekly".into(),
                    Some(300) => "5h".into(),
                    Some(minutes) => format!("{minutes}m"),
                    None => (*key).into(),
                },
                used_percent: window.get("usedPercent").and_then(Value::as_f64),
                resets_at: window
                    .get("resetsAt")
                    .and_then(Value::as_i64)
                    .and_then(|seconds| chrono::DateTime::from_timestamp(seconds, 0))
                    .map(|at| at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true)),
            })
        })
        .collect();
    usage(account, windows)
}

fn parse_claude(initialize: &Value, usage_response: &Value) -> Result<AgentUsage> {
    let info = &initialize["account"];
    let account = AgentAccount {
        email: text(&info["email"]),
        plan: text(&usage_response["subscription_type"])
            .or_else(|| text(&info["subscriptionType"])),
        organization: text(&info["organization"]),
    };
    let limits = &usage_response["rate_limits"];
    let window = |label: String, window: &Value| {
        window.is_object().then(|| AgentUsageWindow {
            label,
            used_percent: window["utilization"].as_f64(),
            resets_at: text(&window["resets_at"]),
        })
    };
    let mut windows: Vec<AgentUsageWindow> = [
        ("five_hour", "5h"),
        ("seven_day", "weekly"),
        ("seven_day_opus", "weekly opus"),
        ("seven_day_sonnet", "weekly sonnet"),
    ]
    .iter()
    .filter_map(|(key, label)| window((*label).into(), &limits[key]))
    .collect();
    for scoped in limits["model_scoped"].as_array().into_iter().flatten() {
        let name = scoped["display_name"].as_str().unwrap_or_default();
        windows.extend(window(format!("weekly {}", name.to_lowercase()), scoped));
    }
    usage(account, windows)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codex_maps_account_and_rate_limit_windows() {
        let usage = parse_codex(
            &json!({"account":{"type":"chatgpt","email":"a@example.com","planType":"pro","workspaceName":null}}),
            &json!({"rateLimits":{"primary":{"usedPercent":42,"windowDurationMins":300,"resetsAt":1796887620},"secondary":{"usedPercent":100,"windowDurationMins":10080,"resetsAt":null},"planType":"pro"}}),
        )
        .unwrap();
        let account = usage.account.unwrap();
        assert_eq!(account.email.as_deref(), Some("a@example.com"));
        assert_eq!(account.plan.as_deref(), Some("pro"));
        assert_eq!(account.organization, None);
        assert_eq!(usage.windows[0].label, "5h");
        assert_eq!(usage.windows[0].used_percent, Some(42.0));
        assert_eq!(
            usage.windows[0].resets_at.as_deref(),
            Some("2026-12-10T07:27:00Z")
        );
        assert_eq!(usage.windows[1].label, "weekly");
        assert_eq!(usage.windows[1].resets_at, None);
        // API key 계정: 한도는 없어도 계정이 없으면 unavailable.
        assert!(parse_codex(&json!({"account":{"type":"apiKey"}}), &Value::Null).is_err());
    }

    #[test]
    fn claude_maps_account_and_utilization_windows() {
        let usage = parse_claude(
            &json!({"account":{"email":"a@example.com","organization":"Org","subscriptionType":"Claude Team"}}),
            &json!({"subscription_type":"team","rate_limits":{
                "five_hour":{"utilization":17,"resets_at":"2026-12-08T11:49:59+00:00"},
                "seven_day":{"utilization":53.6,"resets_at":null},
                "seven_day_opus":null,
                "model_scoped":[{"display_name":"Fable","utilization":60,"resets_at":null}]}}),
        )
        .unwrap();
        let account = usage.account.unwrap();
        assert_eq!(account.plan.as_deref(), Some("team"));
        assert_eq!(account.organization.as_deref(), Some("Org"));
        let labels: Vec<_> = usage.windows.iter().map(|w| w.label.as_str()).collect();
        assert_eq!(labels, ["5h", "weekly", "weekly fable"]);
        assert_eq!(usage.windows[1].used_percent, Some(53.6));
        assert_eq!(
            usage.windows[0].resets_at.as_deref(),
            Some("2026-12-08T11:49:59+00:00")
        );
        // 한도 조회가 비어도(null) 계정은 남는다. 둘 다 없으면 unavailable.
        let partial = parse_claude(&json!({"account":{"email":"a@example.com"}}), &Value::Null);
        assert!(partial.unwrap().windows.is_empty());
        assert!(parse_claude(&json!({}), &json!({"rate_limits":null})).is_err());
    }

    #[test]
    #[ignore = "실제 로그인된 Codex·Claude 계정이 필요한 smoke test"]
    fn reads_real_usage() {
        assert!(read_agent_usage("codex").is_some() || read_agent_usage("claude-code").is_some());
        assert!(read_agent_usage("opencode").is_none());
    }
}
