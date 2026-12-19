//! Exercise the production protocol, subprocess and timeouts using an isolated SDK fixture.
use serde_json::{Value, json};
use sideb_engine::plugins::{
    Plugin, Store,
    runtime::{self, Route},
};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

fn check_pages(engine: &Plugin, provider: &Plugin) -> usize {
    let budget = if engine.info.session_protocol == Some(1) {
        65536
    } else {
        8192
    };
    let source = provider.script_text().unwrap();
    let mut offset = 0;
    let mut pages = 0;
    while offset < 64 {
        let invocation = json!({"source":source,"input":{"api":2,"op":"list","limit":64,
            "offset":offset,"replyBytes":budget}});
        let bytes = runtime::invoke(
            engine,
            provider,
            Route::Music(17),
            serde_json::to_vec(&invocation).unwrap(),
            true,
            Duration::from_secs(6),
        )
        .unwrap();
        assert!(bytes.len() <= budget);
        let reply: Value = serde_json::from_slice(&bytes).unwrap();
        let rows = reply["rows"].as_array().unwrap();
        assert!(!rows.is_empty());
        for row in rows {
            assert_eq!(row["key"], offset.to_string());
            assert_eq!(row["title"], "星の雨🎧".repeat(15));
            offset += 1;
        }
        pages += 1;
        if offset < 64 {
            assert_eq!(reply["nextCursor"], offset.to_string());
        } else {
            assert!(reply.get("nextCursor").is_none());
        }
    }
    assert_eq!(offset, 64);
    runtime::disconnect(Route::Music(17));
    pages
}

fn main() {
    let root = PathBuf::from(std::env::args_os().nth(1).expect("fixture path"));
    assert!(root.join("test-ui.flag").is_file());
    let plugins = Store::at(root.join("Plugins"), root.join("test-catalog.json")).list();
    let active = |id: &str| {
        plugins
            .iter()
            .find(|p| p.info.id == id && p.active())
            .expect("missing test plugin")
    };
    let engine = active("javascript");
    let owner = active("native-panel");
    let script = owner.script_text().unwrap();
    let call = |source: &str, scope: Route, timeout: Duration| {
        let body = json!({"source":source,"input":{"api":2,"event":"ui.input","op":"list","control":"detail","value":"true"}});
        runtime::invoke(
            engine,
            owner,
            scope,
            serde_json::to_vec(&body).unwrap(),
            true,
            timeout,
        )
    };
    let timeout = Duration::from_secs(3);
    let stats = || runtime::metrics(&owner.info.id).unwrap();
    assert_eq!(engine.info.session_protocol, Some(1));
    assert!(runtime::metrics(&owner.info.id).is_none());
    let mut us = vec![];
    for _ in 0..256 {
        let start = Instant::now();
        let bytes = call(&script, Route::Ui, timeout).unwrap();
        us.push(start.elapsed().as_micros());
        let v: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(v["blocks"].as_array().unwrap().len(), 5);
    }
    let cold = us.remove(0);
    us.sort_unstable();
    assert_eq!(stats().calls, 256);
    assert_eq!(stats().launches, 1);
    assert_eq!(stats().active, 0);
    let state = "globalThis.visits=(globalThis.visits||0)+1;return {n:visits};";
    for _ in 0..2 {
        let result = call(state, Route::Ui, timeout).unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&result).unwrap()["n"], 1);
    }
    assert_eq!(stats().launches, 2);
    assert_eq!(stats().active, 1);
    for bad in [
        "throw new Error('fixture');",
        "return {text:'x'.repeat(9000)};",
        "return {request:{}};",
    ] {
        assert!(call(bad, Route::Ui, timeout).is_err());
        assert_eq!(stats().active, 0);
        assert!(call(&script, Route::Ui, timeout).is_ok());
    }
    assert_eq!(stats().errors, 3);
    let list = "return {rows:['音'.repeat(3600)]};";
    assert!(call(list, Route::Music(1), timeout).unwrap().len() > 8192);
    assert_eq!(stats().active, 2);
    assert!(call(list, Route::Music(2), timeout).is_ok());
    assert_eq!(stats().active, 2);
    runtime::disconnect(Route::Music(1));
    assert_eq!(stats().active, 1);
    runtime::disconnect(Route::Music(2));
    assert_eq!(stats().active, 0);
    assert!(call(&script, Route::Ui, Duration::ZERO).is_err());
    assert_eq!(stats().timeouts, 1);
    assert!(call(&script, Route::Ui, timeout).is_ok());
    runtime::invalidate("unrelated");
    assert_eq!(stats().active, 1);
    runtime::invalidate(&engine.info.id);
    assert_eq!(stats().active, 0);
    let trace = json!({"cold_us":cold,"warm_calls":us.len(),"median_us":us[us.len()/2],
        "p95_us":us[(us.len()*95).div_ceil(100)-1],"p99_us":us[us.len()*99/100],
        "calls":stats().calls,"launches":stats().launches,"failures_injected":stats().errors});
    std::fs::write(
        root.join("metrics.json"),
        serde_json::to_vec_pretty(&trace).unwrap(),
    )
    .unwrap();
    println!("{trace}");
    runtime::invalidate(&owner.info.id);
    assert!(runtime::metrics(&owner.info.id).is_none());
    let provider = active("remote-library");
    assert_eq!(check_pages(engine, provider), 1);
    if root.join("released").is_dir() {
        let legacy = Store::at(
            root.join("released/Plugins"),
            root.join("released/test-catalog.json"),
        )
        .list();
        let previous = legacy
            .iter()
            .find(|p| p.info.id == "javascript" && p.active())
            .unwrap();
        assert!(previous.info.session_protocol.is_none());
        let pages = check_pages(previous, provider);
        assert!(pages > 1);
        println!("64 tracks, 64 KiB: one page, 8 KiB: {pages} pages");
    }
    runtime::shutdown();
}
