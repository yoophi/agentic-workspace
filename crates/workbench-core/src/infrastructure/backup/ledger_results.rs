//! Original Durable output/fault shape; credential projection and restored
//! replay compatibility remain separate. Never mutates a result or ledger key.
use super::schema_verifier::{inspect_json_shape, FixtureFailure};
use serde::de::DeserializeOwned;
use workbench_protocol::{
    operations::{
        agent_run_settings::AgentRunSettingsDto, common::EmptyOutput, goal::GoalDto,
        project::ProjectDto, run::AgentRunDto, saved_prompt::SavedPromptDto,
    },
    OperationId, WorkbenchFault,
};
fn typed<T: DeserializeOwned>(bytes: &[u8]) -> Result<usize, FixtureFailure> {
    let mut ignored = 0;
    super::fixture_deserialization::parse::<T>(bytes, &mut ignored)
        .map(|_| ignored)
        .map_err(|_| FixtureFailure::InvalidDatabase)
}
pub(super) fn verify(
    operation: OperationId,
    state: &str,
    bytes: &[u8],
) -> Result<usize, FixtureFailure> {
    inspect_json_shape(bytes).map_err(|e| {
        if e == FixtureFailure::InvalidJson {
            FixtureFailure::InvalidDatabase
        } else {
            e
        }
    })?;
    if state == "failed" {
        return typed::<WorkbenchFault>(bytes);
    }
    if state != "applied" {
        return Err(FixtureFailure::InvalidReferences);
    }
    match operation {
        OperationId::ProjectCreate | OperationId::ProjectUpdate => typed::<ProjectDto>(bytes),
        OperationId::SavedPromptCreate | OperationId::SavedPromptUpdate => {
            typed::<SavedPromptDto>(bytes)
        }
        OperationId::GoalCreate | OperationId::GoalUpdate | OperationId::GoalRecordProgress => {
            typed::<GoalDto>(bytes)
        }
        OperationId::AgentRunSettingsSave => typed::<AgentRunSettingsDto>(bytes),
        OperationId::RunStart => typed::<AgentRunDto>(bytes),
        OperationId::ProjectDelete
        | OperationId::SavedPromptDelete
        | OperationId::GoalClear
        | OperationId::GitCreateWorktree
        | OperationId::GitDeleteWorktree => typed::<EmptyOutput>(bytes),
        _ => Err(FixtureFailure::UnsupportedSchema),
    }
}
