//! The OpenRouter provider against a local stand-in server.

use std::io::{Read, Write};
use std::net::TcpListener;

use fidel_ai::openrouter::{extract_json, parse_response};
use fidel_ai::{AiError, Ask, OpenRouter};
use serde_json::json;

/// Serve these (status, body) replies in order; return the requests seen.
fn serve(replies: Vec<(u16, String)>) -> (String, std::thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/api/v1/chat/completions", listener.local_addr().unwrap());
    let handle = std::thread::spawn(move || {
        let mut seen = Vec::new();
        for (status, body) in replies {
            let (mut s, _) = listener.accept().unwrap();
            let mut got = Vec::new();
            let mut buf = vec![0u8; 65536];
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
            write!(s, "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).unwrap();
            seen.push(String::from_utf8_lossy(&got).to_string());
        }
        seen
    });
    (url, handle)
}

fn reply(text: &str) -> String {
    json!({"choices": [{"message": {"content": text}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 100, "completion_tokens": 20}}).to_string()
}

#[test]
fn json_is_found_in_fenced_or_chatty_answers() {
    assert_eq!(extract_json("{\"a\":1}").unwrap()["a"], 1);
    assert_eq!(extract_json("```json\n{\"a\":2}\n```").unwrap()["a"], 2);
    assert_eq!(extract_json("Sure! {\"a\":3} Hope that helps").unwrap()["a"], 3);
    assert!(extract_json("no json here").is_none());
}

#[test]
fn errors_read_as_plain_messages() {
    assert!(matches!(parse_response(401, &json!({"error": {"message": "x"}})), Err(AiError::BadKey)));
    assert!(matches!(parse_response(429, &json!({"error": {"message": "x"}})), Err(AiError::RateLimited)));
    // OpenRouter sometimes reports an error inside a 200.
    assert!(matches!(
        parse_response(200, &json!({"error": {"code": 429, "message": "x"}})),
        Err(AiError::RateLimited)
    ));
    assert!(matches!(
        parse_response(200, &json!({"choices": [{"message": {"content": "{"}, "finish_reason": "length"}]})),
        Err(AiError::Truncated)
    ));
}

#[test]
fn request_carries_key_model_image_and_schema() {
    let (url, server) = serve(vec![(200, reply("```json\n{\"summary\":\"ok\",\"items\":[]}\n```"))]);
    let or = OpenRouter::new("or-key", "").unwrap().with_url(url);
    let (v, usage) = or.ask("sys", "hello", &["AAAA".into()], &json!({"type": "object"})).unwrap();
    assert_eq!(v["summary"], "ok");
    assert_eq!((usage.input_tokens, usage.cost_usd), (100, 0.0));
    let req = server.join().unwrap().remove(0);
    assert!(req.to_ascii_lowercase().contains("authorization: bearer or-key"));
    assert!(req.contains("\"google/gemma-4-31b-it\""));
    assert!(req.contains("data:image/png;base64,AAAA"));
    assert!(req.contains("response_format"));
}

#[test]
fn falls_back_without_schema_and_retries_bad_json() {
    let (url, server) = serve(vec![
        (400, json!({"error": {"code": 400, "message": "response_format is not supported"}}).to_string()),
        (200, reply("I think the font looks nice.")),
        (200, reply("{\"summary\":\"fixed\",\"items\":[]}")),
    ]);
    let or = OpenRouter::new("k", "some/model").unwrap().with_url(url);
    let (v, usage) = or.ask("sys", "t", &[], &json!({"type": "object"})).unwrap();
    assert_eq!(v["summary"], "fixed");
    assert_eq!(usage.input_tokens, 200, "both answered requests count");
    let seen = server.join().unwrap();
    assert!(seen[0].contains("response_format"));
    assert!(!seen[1].contains("response_format"));
    assert!(seen[2].contains("not valid JSON"));
}
