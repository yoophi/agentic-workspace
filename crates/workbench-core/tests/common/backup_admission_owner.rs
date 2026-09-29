//! Private immutable fixture construction only, never live storage access.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use workbench_core::{
    application::backup_verification::ArchiveDecoder,
    domain::backup::{ManifestLimits, StoreId},
    infrastructure::backup::fixture_payloads::ImmutableFixturePayloads,
};
pub fn owner(
    settings: Option<Value>,
    ledger: Option<Vec<u8>>,
    omitted: [u64; 2],
    extra: &[(StoreId, Value)],
    ledger_schema: u32,
) -> ImmutableFixturePayloads {
    let mut bodies: [Option<Box<[u8]>>; 10] = std::array::from_fn(|i| {
        Some(
            if i == 7 {
                br#"{"fontSizeStep":0}"#.to_vec()
            } else {
                b"[]".to_vec()
            }
            .into_boxed_slice(),
        )
    });
    bodies[3] = settings.map(|v| serde_json::to_vec(&v).unwrap().into_boxed_slice());
    bodies[6] = ledger.map(Vec::into_boxed_slice);
    for (id, value) in extra {
        let index = StoreId::ALL.iter().position(|s| s == id).unwrap();
        bodies[index] = Some(serde_json::to_vec(value).unwrap().into_boxed_slice());
    }
    let stores:Vec<_>=StoreId::ALL.iter().zip(bodies.iter()).map(|(id,b)|{
        let count=match id {StoreId::AgentRunSettings=>omitted[0],StoreId::Ledger=>omitted[1],_=>0};
        let payload=match b {Some(b)=>json!({"state":"present","bytes":b.len(),"sha256":format!("{:x}",Sha256::digest(b)),"schema":if *id==StoreId::Ledger {ledger_schema} else {0}}),None=>json!({"state":"absent"})};
        json!({"id":id,"projection":{"kind":match id {StoreId::AgentRunSettings=>"agent-env-excluded",StoreId::Ledger=>"typed-ledger-env-excluded",_=>"private-metadata"},"omitted_values":count,"requires_reconfiguration":count>0},"payload":payload})
    }).collect();
    let manifest=serde_json::to_vec(&json!({"format_version":1,"source":"legacy-import","producer":{"artifact":"fixture","protocol_revision":"v1","storage_schema":3},"snapshot":{"id":"fixture","server_epoch":"fixture","ledger_cursor":0},"stores":stores})).unwrap();
    let mut decoder = ArchiveDecoder::new(ManifestLimits::default()).unwrap();
    let mut header = b"AWBKP001".to_vec();
    header.extend((manifest.len() as u64).to_le_bytes());
    header.extend(manifest);
    decoder.push(&header, false, |_, _| Ok(())).unwrap();
    for (i, b) in bodies.iter().enumerate() {
        if let Some(b) = b {
            let mut header = vec![i as u8];
            header.extend((b.len() as u64).to_le_bytes());
            decoder.push(&header, false, |_, _| Ok(())).unwrap();
            for chunk in b.chunks(64 * 1024) {
                decoder.push(chunk, false, |_, _| Ok(())).unwrap();
            }
        }
    }
    ImmutableFixturePayloads::bind(decoder.finish().unwrap(), bodies, 16 * 1024 * 1024).unwrap()
}
