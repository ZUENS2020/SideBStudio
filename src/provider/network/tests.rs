use super::*;
#[test]
fn request_headers_allow_custom_but_keep_transport_headers() {
    let allowed = json!({"headers": {
        "User-Agent": "Example/1.0",
        "Referer": "https://example.org/"
    }});
    let parsed = request_headers(&allowed).unwrap();
    assert!(parsed.contains(&("User-Agent".into(), "Example/1.0".into())));
    assert!(parsed.contains(&("Referer".into(), "https://example.org/".into())));
    for headers in [
        json!({"headers": {"Cookie": "MUSIC_U=x"}}),
        json!({"headers": {"Content-Type": "text/plain"}}),
        json!({"headers": {"Content-Length": "10"}}),
        json!({"headers": {"Host": "evil.example"}}),
        json!({"headers": {"X-Test": "a\r\nb"}}),
        json!({"headers": {"bad name": "x"}}),
        json!({"headers": "no"}),
        json!({"headers": {
            "a":"1","b":"1","c":"1","d":"1","e":"1","f":"1","g":"1","h":"1","i":"1"
        }}),
    ] {
        assert!(request_headers(&headers).is_err());
    }
}

#[test]
fn routing_requires_both_role_and_grant() {
    let hosts = vec!["a.example.org".into(), "b.example.org".into()];
    let grants = BTreeSet::from(["b.example.org".into(), "c.example.org".into()]);
    let plan = json!({"domain":"b.example.org"});
    assert_eq!(domain(&plan, &hosts, &grants).unwrap(), "b.example.org");
    assert!(domain(&json!({}), &hosts, &grants).is_err());
    assert!(domain(&plan, &hosts[..1], &grants).is_err());
    assert!(domain(&json!({"domain":"c.example.org"}), &hosts, &grants).is_err());
    assert!(domain(&plan, &hosts, &BTreeSet::new()).is_err());
}

#[test]
fn session_cookies_stay_on_one_exact_origin() {
    let mut cookies = Cookies::default();
    let mut fields = HeaderMap::new();
    fields.insert("set-cookie", "test=one; Path=/".parse().unwrap());
    cookies.record("a.example.org", &fields);
    for host in ["a.example.org", "b.example.org", "cdn.a.example.org"] {
        let mut req = api_request(&json!({"path":"/"}), host, false).unwrap();
        cookies.attach(host, &mut req).unwrap();
        assert_eq!(
            req.headers().contains_key("cookie"),
            host == "a.example.org"
        );
    }
}

#[test]
fn reject_ambiguous_or_unsupported_requests() {
    for plan in [
        json!({"path":"/","json":true,"body":"x"}),
        json!({"path":"/","method":"GET","json":null}),
        json!({"path":"/","method":"DELETE"}),
        json!({"path":"/","method":"TRACE"}),
        json!({"path":"/","method":"CONNECT"}),
        json!({"path":"//other.org/path"}),
        json!({"path":"/","responseType":"unknown"}),
        json!({"path":"/","headers":{"X-Test":"a","x-test":"b"}}),
    ] {
        assert!(api_request(&plan, "a.example.org", false).is_err());
    }
    let legacy = api_request(&json!({"path":"/","body":"a=1"}), "a.example.org", false).unwrap();
    assert_eq!(legacy.method(), "POST");
    assert_eq!(
        legacy.headers()["content-type"],
        "application/x-www-form-urlencoded"
    );
    assert_eq!(decode(&json!({}), vec![]).unwrap(), Value::Null);
    assert_eq!(
        decode(&json!({"responseType":"text"}), b"ok".to_vec()).unwrap(),
        "ok"
    );
}

// Only the test transport uses loopback. Validate production plans before replacing the URI.
fn capture(mut req: ApiRequest) -> (String, String) {
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
    };
    let server = TcpListener::bind("127.0.0.1:0").unwrap();
    *req.uri_mut() = format!("http://{}/check", server.local_addr().unwrap())
        .parse()
        .unwrap();
    let listener = std::thread::spawn(move || {
        let (mut conn, _) = server.accept().unwrap();
        conn.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        let mut reader = BufReader::new(&mut conn);
        let mut headers = String::new();
        let mut len = 0;
        loop {
            let mut line = String::new();
            assert!(reader.read_line(&mut line).unwrap() > 0);
            if line == "\r\n" {
                break;
            }
            if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                len = n.trim().parse().unwrap();
            }
            headers.push_str(&line);
        }
        let mut body = vec![0; len];
        reader.read_exact(&mut body).unwrap();
        conn.write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n")
            .unwrap();
        (
            headers.to_ascii_lowercase(),
            String::from_utf8(body).unwrap(),
        )
    });
    let config = Agent::config_builder()
        .proxy(None)
        .allow_non_standard_methods(true)
        .timeout_global(Some(Duration::from_secs(4)))
        .build();
    assert_eq!(
        send(&Agent::new_with_config(config), req).unwrap().status(),
        204
    );
    listener.join().unwrap()
}

#[test]
fn actual_api_methods_and_json_on_wire() {
    for verb in [
        "GET", "HEAD", "OPTIONS", "POST", "PATCH", "PUT", "DELETE", "PROPFIND",
    ] {
        let mut plan = json!({"path":"/items","method":verb,"headers":{"X-Test":"api"}});
        let has_body = matches!(verb, "POST" | "PUT" | "PATCH" | "DELETE" | "PROPFIND");
        if has_body {
            plan["json"] = json!({"name":"曲目"});
        }
        let (headers, body) = capture(api_request(&plan, "a.example.org", true).unwrap());
        assert!(headers.starts_with(&format!("{} /check ", verb.to_lowercase())));
        assert!(headers.contains("x-test: api"));
        if has_body {
            assert!(headers.contains("content-type: application/json"));
            assert_eq!(body, plan["json"].to_string());
        } else {
            assert!(body.is_empty());
        }
    }
}

#[test]
fn stream_headers_reach_media_only() {
    let hosts = vec!["example.org".to_string()];
    let grants = BTreeSet::from([hosts[0].clone()]);
    let url = "https://cdn.example.org/music.mp3";
    assert!(media_request(&json!(url), &hosts, &grants).is_ok());
    let stream = json!({"url":url,"headers":{"X-Playback":"sample"}});
    let (_, req) = media_request(&stream, &hosts, &grants).unwrap();
    let (headers, _) = capture(req.map(|_| None));
    assert!(headers.contains("x-playback: sample") && !headers.contains("cookie:"));
    assert!(media_request(&stream, &hosts, &BTreeSet::new()).is_err());
    assert!(
        media_request(
            &json!({"url":url,"headers":{"Cookie":"a=b"}}),
            &hosts,
            &grants
        )
        .is_err()
    );
    assert!(media_request(&json!("https://notexample.org/music.mp3"), &hosts, &grants).is_err());
}

#[test]
fn explicit_continuations_are_bounded() {
    let result = sequence(
        json!({}),
        |i| {
            Ok(match i["step"].as_u64().unwrap() {
                0 => json!({"http":{"path":"/one"},"state":"carry"}),
                1 => {
                    assert_eq!(i["state"], "carry");
                    assert_eq!(i["response"], "/one");
                    json!({"http":{"path":"/two"}})
                }
                _ => json!({"value":i["response"]}),
            })
        },
        |http| Ok((200, http["path"].clone())),
    )
    .unwrap();
    assert_eq!(result["value"], "/two");
    for (continued, repeated, limit) in [(false, false, 1), (true, true, 1), (true, false, 4)] {
        let mut calls = 0;
        assert!(
            sequence(
                json!({}),
                |i| Ok(
                    json!({"http":{"path":if repeated {json!(0)}else{i["step"].clone()}},
            "state":continued.then_some(true)})
                ),
                |_| {
                    calls += 1;
                    Ok((204, Value::Null))
                }
            )
            .is_err()
        );
        assert_eq!(calls, limit);
    }
}
