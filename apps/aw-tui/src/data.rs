use std::{path::Path, sync::Arc};

use serde::de::DeserializeOwned;
use workbench_client::{
    application::admission::{admit, CallerProfile},
    domain::limits::Limits,
    infrastructure::{
        http::HttpConnection,
        locator::{read_descriptor, LocatedEndpoint},
    },
    ports::{CallTransport, ClientError},
};
use workbench_protocol::{
    operations::{bench::BenchSummaryDto, project::ProjectDto},
    CallRequest, OperationId,
};

#[derive(Default)]
pub struct Snapshot {
    pub endpoint: Option<Arc<LocatedEndpoint>>,
    pub projects: Vec<ProjectDto>,
    pub benches: Vec<BenchSummaryDto>,
}

async fn query<T: DeserializeOwned>(
    client: &mut HttpConnection,
    operation: OperationId,
) -> Result<T, ClientError> {
    admit(operation.as_str(), CallerProfile::Owner)
        .map_err(|_| ClientError::PrerequisiteUnavailable)?;
    let reply = client
        .call(&CallRequest::query(operation, serde_json::json!({})))
        .await?;
    T::deserialize(reply.output().ok_or(ClientError::Protocol)?).map_err(|_| ClientError::Protocol)
}

pub async fn load(descriptor: &Path) -> Result<Snapshot, ClientError> {
    let endpoint = read_descriptor(descriptor, CallerProfile::Owner)?;
    let endpoint = Arc::new(endpoint);
    let mut client = HttpConnection::connect(endpoint.clone(), Limits::default()).await?;
    let result = async {
        Ok(Snapshot {
            endpoint: Some(endpoint),
            projects: query(&mut client, OperationId::ProjectList).await?,
            benches: query(&mut client, OperationId::BenchList).await?,
        })
    }
    .await;
    client.close().await?;
    result
}
