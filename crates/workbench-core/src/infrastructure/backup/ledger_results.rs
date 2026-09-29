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
#[derive(Default)]
pub(super) struct ResultShapeEvidence {
    pub ignored_members: usize,
    pub environment_entries: usize,
    pub opaque_surfaces: usize,
}
fn parsed<T: DeserializeOwned>(bytes: &[u8]) -> Result<(T, usize), FixtureFailure> {
    let mut ignored = 0;
    let value = super::fixture_deserialization::parse::<T>(bytes, &mut ignored)
        .map_err(|_| FixtureFailure::InvalidDatabase)?;
    Ok((value, ignored))
}
fn typed<T: DeserializeOwned>(bytes: &[u8]) -> Result<ResultShapeEvidence, FixtureFailure> {
    let (_, ignored_members) = parsed::<T>(bytes)?;
    Ok(ResultShapeEvidence {
        ignored_members,
        ..Default::default()
    })
}
pub(super) fn verify(
    operation: OperationId,
    state: &str,
    bytes: &[u8],
) -> Result<ResultShapeEvidence, FixtureFailure> {
    inspect_json_shape(bytes).map_err(|e| {
        if e == FixtureFailure::InvalidJson {
            FixtureFailure::InvalidDatabase
        } else {
            e
        }
    })?;
    if state == "failed" {
        let (fault, ignored_members) = parsed::<WorkbenchFault>(bytes)?;
        return Ok(ResultShapeEvidence {
            ignored_members,
            opaque_surfaces: usize::from(fault.details.is_some()),
            environment_entries: 0,
        });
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
        OperationId::AgentRunSettingsSave => {
            let (settings, ignored_members) = parsed::<AgentRunSettingsDto>(bytes)?;
            let environment_entries = settings.command_overrides.global_env.len()
                + settings
                    .command_overrides
                    .profiles
                    .iter()
                    .map(|p| p.env.len())
                    .sum::<usize>();
            Ok(ResultShapeEvidence {
                ignored_members,
                environment_entries,
                opaque_surfaces: 0,
            })
        }
        OperationId::RunStart => typed::<AgentRunDto>(bytes),
        OperationId::ProjectDelete
        | OperationId::SavedPromptDelete
        | OperationId::GoalClear
        | OperationId::GitCreateWorktree
        | OperationId::GitDeleteWorktree => typed::<EmptyOutput>(bytes),
        _ => Err(FixtureFailure::UnsupportedSchema),
    }
}
