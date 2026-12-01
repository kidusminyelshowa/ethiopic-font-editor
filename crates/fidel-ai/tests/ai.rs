//! The AI layer without the network: request shape, response reading, and
//! one round trip against a local stand-in server.

use std::io::{Read, Write};
use std::net::TcpListener;

use fidel_ai::client::parse_response;
use fidel_ai::tasks::{proposals_schema, read_proposals};
use fidel_ai::{glyph_table, AiError, Claude, Usage};
use fidel_core::defaults::geez_project;
use fidel_core::*;
use serde_json::json;

fn project() -> Project {
    let mut p = geez_project(Metrics::default());
    for id in ["ha", "la"] {
        let base = p.bases.get_mut(id).unwrap();
        base.advance_width = 600.0;
        base.contours =
            vec![Contour::rect(0, Some(Part::Stem), Vec2::new(60.0, 0.0), Vec2::new(140.0, 700.0))];
    }
    p
}

#[test]
fn table_lists_drawn_bases_with_sidebearings() {
    let rows = glyph_table(&project());
    let ha = rows.iter().find(|r| r.ch == 'ሀ').expect("ሀ is drawn");
    assert_eq!((ha.target.as_str(), ha.advance, ha.lsb, ha.rsb, ha.top), ("base:ha", 600, 60, 460, 700));
    assert!(rows.iter().all(|r| r.ch != 'ሐ'), "undrawn bases are left out");
}

#[test]
fn request_asks_for_json_with_fallbacks() {
    let body = Claude::body("sys", "text", &["AAAA".into()], &proposals_schema());
    assert_eq!(body["model"], "claude-opus-5-5");
    assert_eq!(body["output_config"]["format"]["type"], "json_schema");
    assert_eq!(body["fallbacks"], "default");
    assert_eq!(body["messages"][0]["content"][0]["type"], "image");
    assert_eq!(body["messages"][0]["content"][1]["text"], "text");
}

#[test]
fn responses_become_answers_or_plain_errors() {
    let ok = json!({"stop_reason": "end_turn", "content": [{"type": "thinking", "thinking": ""}, {"type": "text", "text": "{\"a\":1}"}], "usage": {"input_tokens": 1000, "output_tokens": 100}});
    let (v, usage) = parse_response(200, &ok).unwrap();
    assert_eq!(v["a"], 1);
    assert!((usage.dollars() - 0.006).abs() < 1e-9);
    assert!(matches!(parse_response(401, &json!({})), Err(AiError::BadKey)));
    assert!(matches!(parse_response(429, &json!({})), Err(AiError::RateLimited)));
    assert!(matches!(
        parse_response(200, &json!({"stop_reason": "refusal", "content": []})),
        Err(AiError::Refused)
    ));
    assert!(matches!(Claude::new("  "), Err(AiError::NoKey)));
}

#[test]
fn proposals_for_unknown_characters_are_dropped() {
    let p = project();
    let v = json!({
        "summary": "s",
        "spacing": [{"ch": "ሀ", "lsb": 50, "rsb": 50, "reason": "r"}, {"ch": "ሐ", "lsb": 1, "rsb": 1, "reason": "not drawn"}],
        "kerning": [{"left": "ሀ", "right": "ለ", "value": -20, "reason": "r"}, {"left": "ሀለ", "right": "ለ", "value": -5, "reason": "bad"}],
    });
    let pr = read_proposals(&p, &v, Usage::default()).unwrap();
    assert_eq!(pr.spacing.len(), 1);
    assert_eq!(pr.spacing[0].target, "base:ha");
    assert_eq!(pr.kerning.len(), 1);
}

#[test]
fn round_trip_through_a_local_server() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1/messages", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let mut buf = vec![0u8; 65536];
        let mut got = Vec::new();
        // Read headers and body (small request).
        loop {
            let n = s.read(&mut buf).unwrap();
            got.extend_from_slice(&buf[..n]);
            let text = String::from_utf8_lossy(&got);
            if let Some(h) = text.find("\r\n\r\n") {
                let len: usize = text[..h]
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .map(|v| v.trim().parse().unwrap())
                    })
                    .unwrap_or(0);
                if got.len() >= h + 4 + len {
                    break;
                }
            }
        }
        let body = r#"{"stop_reason":"end_turn","content":[{"type":"text","text":"{\"summary\":\"fine\",\"items\":[]}"}],"usage":{"input_tokens":10,"output_tokens":5}}"#;
        write!(s, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).unwrap();
        String::from_utf8_lossy(&got).to_string()
    });
    let claude = Claude::new("test-key").unwrap().with_url(url);
    let review = fidel_ai::tasks::review(&claude, &project(), "AAAA").unwrap();
    assert_eq!(review.summary, "fine");
    assert_eq!(review.usage.output_tokens, 5);
    let request = server.join().unwrap().to_ascii_lowercase();
    assert!(request.contains("x-api-key: test-key"));
    assert!(request.contains("anthropic-version: 2026-10-21"));
    assert!(request.contains("anthropic-beta: server-side-fallback-2026-07-01"));
}
