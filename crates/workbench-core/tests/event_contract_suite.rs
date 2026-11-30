//! 039 SC-003·SC-004: 이벤트 구독 fixture(`crates/workbench-protocol/fixtures/events`)를 in-memory와 테스트 WebSocket
//! 두 경로로 실행하고, 각각 기대값과 맞는지·서로 같은지 확인한다.

mod support;

use support::event_fixtures::{self, check, comparable, run_in_memory, run_ws};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn every_event_fixture_matches_on_in_memory_and_ws_paths() {
    let filter = std::env::var("WORKBENCH_FIXTURE_FILTER").ok();
    let all: Vec<_> = event_fixtures::load_all()
        .into_iter()
        .filter(|fixture| {
            filter
                .as_deref()
                .is_none_or(|prefix| fixture.name.starts_with(prefix))
        })
        .collect();
    assert!(filter.is_some() || all.len() >= 15, "found {}", all.len());
    for fixture in &all {
        let (memory, memory_ctx) = run_in_memory(fixture).await;
        check(
            &format!("{} [in-memory]", fixture.name),
            fixture,
            &memory,
            &memory_ctx,
        );
        if fixture.in_memory_only {
            continue;
        }
        let (ws, ws_ctx) = run_ws(fixture).await;
        check(&format!("{} [ws]", fixture.name), fixture, &ws, &ws_ctx);
        assert_eq!(
            comparable(&ws, &ws_ctx),
            comparable(&memory, &memory_ctx),
            "{}: ws and in-memory diverge",
            fixture.name
        );
    }
}

#[tokio::test]
async fn live_subscriber_and_late_replay_receive_the_same_submitted_prompt() {
    use serde_json::json;
    use std::time::Duration;
    use support::{
        command_request,
        http_harness::{Harness, TOKEN_DESKTOP},
        query_request,
        scripted_run_engine::RunScript,
        BenchHarness,
    };
    use workbench_protocol::{events::EventFrame, OperationId, StreamCursor};

    let bench = BenchHarness::new(RunScript {
        prompt_lifecycle: true,
        ..Default::default()
    });
    let id = bench.open().await;
    bench.start(&id, "shared").await.unwrap();
    let server = Harness::spawn(bench.rt.runtime.clone()).await;
    let mut ws = server
        .subscribe(
            TOKEN_DESKTOP,
            vec![StreamCursor {
                stream_id: "run:shared".into(),
                epoch: bench.rt.runtime.epoch().into(),
                after_sequence: 0,
            }],
        )
        .await;
    // Reading the initial turn through its end also proves the subscriber is live.
    let next_event = |frame| match frame {
        Some(EventFrame::Event { event }) => event,
        other => panic!("expected a run event, got {other:?}"),
    };
    let wait = Duration::from_secs(5);
    let after = loop {
        let event = next_event(ws.next_frame(wait).await);
        if event.body["status"] == "promptCompleted" {
            break event.sequence;
        }
    };
    let text = "같은 질문\n다음 줄";
    server
        .call(
            Some(TOKEN_DESKTOP),
            &command_request(
                OperationId::RunSendPrompt,
                "client-a-prompt",
                json!({"benchId":id,"runId":"shared","prompt":text}),
            ),
        )
        .await
        .unwrap();
    let replay = server
        .call(
            Some(TOKEN_DESKTOP),
            &query_request(
                OperationId::RunReplay,
                json!({"benchId":id,"runId":"shared","afterSequence":after}),
            ),
        )
        .await
        .unwrap();
    let records = replay.output().unwrap()["events"].as_array().unwrap();
    assert_eq!(records.len(), 4);
    assert_eq!(
        records[0]["event"],
        json!({"type":"userMessage","text":text})
    );
    assert_eq!(records[1]["event"]["status"], "promptSent");
    assert_eq!(
        records[2]["event"],
        json!({"type":"agentMessage","text":text})
    );
    assert_eq!(records[3]["event"]["status"], "promptCompleted");
    for (i, record) in records.iter().enumerate() {
        let live = next_event(ws.next_frame(wait).await);
        assert_eq!(live.sequence, after + i as u64 + 1);
        assert_eq!(record["sequence"], live.sequence);
        assert!(!live.event_id.is_empty());
        assert_eq!(record["eventId"], live.event_id);
        assert_eq!(record["event"], live.body);
    }
}
