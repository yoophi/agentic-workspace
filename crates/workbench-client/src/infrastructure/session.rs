//! Interactive operations for an owner-selected session on one proven server instance.
//! Generic CLI calls retain their separate admission policy.
use super::{http::HttpConnection, locator::LocatedEndpoint};
use crate::{
    domain::limits::Limits,
    ports::{CallTransport, ClientError},
};
use serde::de::DeserializeOwned;
use serde_json::json;
use std::{path::Path, sync::Arc};
use workbench_protocol::{
    operations::{
        agent::{AgentDescriptorDto, ProviderSessionDto},
        bench::{BenchOpenOutput, BenchSummaryDto},
        project::ProjectDto,
        run::{AgentRunDto, RunReplayDto},
    },
    CallRequest, IdempotencyKey, OperationId,
};

#[derive(Clone)]
pub struct SessionClient(Arc<LocatedEndpoint>);

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RunAddress {
    pub bench_id: String,
    pub run_id: String,
}

#[derive(Default)]
pub struct ModelSelection {
    pub model: Option<String>,
    pub effort: Option<String>,
}

pub enum SessionStart<'a> {
    Fresh(&'a str),
    Resume(&'a ProviderSessionDto),
}

fn command(operation: OperationId, input: serde_json::Value, key: IdempotencyKey) -> CallRequest {
    CallRequest {
        idempotency_key: Some(key),
        ..CallRequest::query(operation, input)
    }
}

impl SessionClient {
    pub fn new(endpoint: Arc<LocatedEndpoint>) -> Self {
        Self(endpoint)
    }

    async fn request<T: DeserializeOwned>(&self, request: CallRequest) -> Result<T, ClientError> {
        let mut conn = HttpConnection::connect(self.0.clone(), Limits::default()).await?;
        let reply = conn.send_call(&request).await;
        conn.close().await?;
        T::deserialize(reply?.output().ok_or(ClientError::Protocol)?)
            .map_err(|_| ClientError::Protocol)
    }

    pub async fn saved(
        &self,
        agent: &str,
        cwd: &str,
    ) -> Result<Vec<ProviderSessionDto>, ClientError> {
        if cwd.trim().is_empty() {
            return Err(ClientError::InvalidInput);
        }
        self.request(CallRequest::query(
            OperationId::AgentListProviderSessions,
            json!({ "agentId": agent, "cwd": cwd }),
        ))
        .await
    }

    pub async fn benches(&self) -> Result<Vec<BenchSummaryDto>, ClientError> {
        self.request(CallRequest::query(OperationId::BenchList, json!({})))
            .await
    }

    pub async fn bench_for_directory(&self, cwd: &str) -> Result<String, ClientError> {
        let benches = self.benches().await?;
        let owner = workbench_protocol::AuthenticatedPrincipal::owner().subject;
        if let Some(bench) = benches.into_iter().find(|b| {
            b.owner == owner.as_str() && Path::new(&b.working_directory) == Path::new(cwd)
        }) {
            return Ok(bench.bench_id);
        }
        self.open_bench(cwd, IdempotencyKey::random()).await
    }

    async fn open_bench(&self, cwd: &str, key: IdempotencyKey) -> Result<String, ClientError> {
        Ok(self
            .request::<BenchOpenOutput>(command(
                OperationId::BenchOpen,
                json!({"workingDirectory":cwd}),
                key,
            ))
            .await?
            .bench_id)
    }

    pub async fn projects(&self) -> Result<Vec<ProjectDto>, ClientError> {
        self.request(CallRequest::query(OperationId::ProjectList, json!({})))
            .await
    }

    pub async fn register_project(
        &self,
        name: &str,
        directory: &str,
    ) -> Result<ProjectDto, ClientError> {
        self.request(CallRequest::command(
            OperationId::ProjectCreate,
            json!({"name": name, "workingDirectory":directory}),
        ))
        .await
    }

    pub async fn agents(&self) -> Result<Vec<AgentDescriptorDto>, ClientError> {
        self.request(CallRequest::query(OperationId::AgentList, json!({})))
            .await
    }

    pub async fn start(
        &self,
        cwd: &str,
        bench: Option<String>,
        start: SessionStart<'_>,
        selection: &ModelSelection,
        bench_key: IdempotencyKey,
        start_key: IdempotencyKey,
    ) -> Result<RunAddress, ClientError> {
        if cwd.trim().is_empty() {
            return Err(ClientError::InvalidInput);
        }
        let mut request = match start {
            SessionStart::Fresh(agent) if !agent.trim().is_empty() => json!({
                "agentId": agent, "cwd": cwd, "goal": "New session", "resumePolicy": "fresh"
            }),
            SessionStart::Resume(session)
                if !session.id.trim().is_empty()
                    && session.cwd.as_deref().map(Path::new) == Some(Path::new(cwd)) =>
            {
                json!({
                    "agentId": session.agent_id, "cwd": cwd,
                    "goal": session.title.as_deref().unwrap_or("Resume session"),
                    "resumeSessionId": session.id, "resumePolicy": "resumeRequired"
                })
            }
            _ => return Err(ClientError::InvalidInput),
        };
        if let Some(model) = &selection.model {
            request["modelId"] = json!(model);
        }
        if let Some(effort) = &selection.effort {
            request["effortId"] = json!(effort);
        }
        let bench_id = match bench {
            Some(id) => id,
            None => self.open_bench(cwd, bench_key).await?,
        };
        let input = json!({"benchId": bench_id, "request": request});
        let run: AgentRunDto = self
            .request(command(OperationId::RunCreateSession, input, start_key))
            .await?;
        Ok(RunAddress {
            bench_id,
            run_id: run.id,
        })
    }

    pub fn same_server(&self, other: &Self) -> bool {
        self.0.identity() == other.0.identity()
    }

    pub async fn cancel(&self, run: &RunAddress) -> Result<(), ClientError> {
        self.request(CallRequest::command(
            OperationId::RunCancel,
            json!({"benchId":run.bench_id,"runId":run.run_id}),
        ))
        .await
    }

    pub async fn replay(&self, run: &RunAddress, after: u64) -> Result<RunReplayDto, ClientError> {
        self.request(CallRequest::query(
            OperationId::RunReplay,
            json!({"benchId":run.bench_id,"runId":run.run_id,"afterSequence":after}),
        ))
        .await
    }

    pub async fn prompt(
        &self,
        run: &RunAddress,
        prompt: &str,
        key: IdempotencyKey,
    ) -> Result<(), ClientError> {
        self.request(command(
            OperationId::RunSendPrompt,
            json!({"benchId":run.bench_id,"runId":run.run_id,"prompt":prompt}),
            key,
        ))
        .await
    }

    pub async fn respond(
        &self,
        run: &RunAddress,
        permission: &str,
        option: &str,
    ) -> Result<(), ClientError> {
        let input = json!({
            "benchId": run.bench_id, "runId": run.run_id,
            "permissionId": permission, "optionId": option
        });
        self.request(CallRequest::command(
            OperationId::RunRespondPermission,
            input,
        ))
        .await
    }
}
