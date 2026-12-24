//! A live stream where there is no tokio, as on Cloudflare Workers: its pace,
//! its end and its heartbeat run on JavaScript's clock and timers. It compiles
//! without them as well, and panics once it is asked for the time.
#![cfg(target_family = "wasm")]

use std::time::Duration;

use askama_datastar::{Html, Pace, paced, stream};
use futures_util::StreamExt as _;
use futures_util::stream::{pending, repeat};
use wasm_bindgen_test::wasm_bindgen_test;
use web_time::Instant;

#[wasm_bindgen_test]
async fn changes_are_a_throttle_apart_until_the_lifetime_is_over() {
    let pace = Pace {
        throttle: Duration::from_millis(200),
        lifetime: Duration::from_millis(500),
    };
    let start = Instant::now();
    let changes: Vec<Duration> = paced(repeat(()), pace)
        .map(|()| start.elapsed())
        .collect()
        .await;
    assert_eq!(changes.len(), 3, "at 0, 200 and 400 ms: {changes:?}");
    for (n, at) in (0..).zip(&changes) {
        assert!(*at >= pace.throttle * n, "{changes:?}");
    }
    assert!(start.elapsed() >= pace.lifetime);
}

#[wasm_bindgen_test]
async fn a_quiet_stream_sends_a_heartbeat() {
    let start = Instant::now();
    let mut body = stream(pending::<askama_datastar::PatchElements>())
        .into_body()
        .into_data_stream();
    let beat = body.next().await.expect("a heartbeat").expect("a body");
    assert_eq!(&*beat, b"event: datastar-heartbeat\n\n");
    assert!(start.elapsed() >= Duration::from_secs(15));
}

#[wasm_bindgen_test]
async fn an_answer_is_read_for_as_long_as_it_is_waited_for() {
    let router = axum::Router::new().fallback(|| async {
        let patch = Html::trusted("<p id=a></p>").patch();
        stream(futures_util::stream::iter([patch]).chain(pending()))
    });
    let (status, answer) =
        askama_datastar::escaping::get(&router, "/", true, Duration::from_millis(100)).await;
    assert!(status.is_success());
    assert!(answer.contains("<p id=a></p>"), "{answer}");
}
