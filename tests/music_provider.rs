//! Run in a disposable profile with the reviewed API 2 JS worker and source package.
use serde_json::Value;
use side_b::{
    plugins::{self, Store},
    provider::Session,
};
use std::path::Path;

#[test]
#[ignore = "requires disposable SIDEB_HOME, SIDEB_MUSIC_PACKAGE, SIDEB_JS_PACKAGE and network"]
fn native_qr() {
    let home = std::env::var_os("SIDEB_HOME").expect("isolated profile");
    let dir = Path::new(&home);
    assert!(dir.join("provider-test.flag").is_file() && !dir.join("Plugins").exists());
    let store = Store::local();
    for key in ["SIDEB_JS_PACKAGE", "SIDEB_MUSIC_PACKAGE"] {
        let file = std::env::var_os(key).unwrap();
        let m = store.install(Path::new(&file)).unwrap();
        store.enable(&m.id, true).unwrap();
    }
    plugins::refresh();
    let id = "netease-music";
    assert!(Session::new(id).is_err());
    store.permit(id, "interfacepc.music.163.com", true).unwrap();
    store.permit(id, "music.163.com", true).unwrap();
    let s = Session::new(id).unwrap();
    let page = s.call("list", "root", Value::Null, 0).unwrap();
    assert_eq!(page["rows"].as_array().unwrap().len(), 4);
    let begin = s.call("login", "", Value::Null, 0).unwrap();
    let url = begin["qr"].as_str().unwrap();
    assert!(s.validate_qr(url));
    assert!(qrcode::QrCode::new(url.as_bytes()).is_ok());
    let reply = s
        .call("poll", begin["challenge"].as_str().unwrap(), Value::Null, 0)
        .unwrap();
    assert!(reply["waiting"] == true);
    store
        .permit(id, "interfacepc.music.163.com", false)
        .unwrap();
    assert!(s.call("account", "", Value::Null, 0).is_err());
}

#[test]
#[ignore = "requires isolated test profile with a signed JS worker and mock music source"]
fn simulated_account_isolation() {
    use side_b::provider::{logout, session};
    let root = side_b::platform::home();
    assert!(root.join("mock-test.flag").is_file());
    let store = Store::local();
    for name in ["SIDEB_JS_PACKAGE", "SIDEB_MOCK_PACKAGE"] {
        let path = std::env::var_os(name).unwrap();
        let info = store.install(Path::new(&path)).unwrap();
        store.enable(&info.id, true).unwrap();
    }
    plugins::refresh();
    store.permit("mock-music", "example.org", true).unwrap();
    // The real-window probe is opt-in, even for a disposable test profile.
    if root.join("public-audio-test.flag").is_file() {
        store.permit("mock-music", "mdn.github.io", true).unwrap();
    }
    let mount = |user: &str| {
        let provider = Session::new("mock-music").unwrap();
        let reply = provider.call("account", user, Value::Null, 0).unwrap();
        provider.mount(&reply).unwrap()
    };
    let a = mount("one");
    let b = mount("two");
    let first = session(&a).unwrap();
    let second = session(&b).unwrap();
    let reply = first.call("list", "root", Value::Null, 0).unwrap();
    assert_eq!(reply["rows"][0]["title"], "one");
    assert_eq!(reply["chosen"], "auto");
    first.cycle_quality().unwrap();
    first.call("list", "save", Value::Null, 0).unwrap();
    let isolated = second.call("list", "root", Value::Null, 0).unwrap();
    assert!(isolated["saved"].is_null());
    assert_eq!(isolated["chosen"], "auto");
    let stream = first.call("resolve", "1", Value::Null, 0).unwrap();
    assert_eq!(stream["stream"]["headers"]["Accept"], "audio/mpeg");
    if !root.join("public-audio-test.flag").is_file() {
        let error = first
            .call("list", "missing-grant", Value::Null, 0)
            .unwrap_err();
        assert!(error.to_string().contains("授权"));
    }
    assert!(first.begin_favorite("ok", true));
    first.send_favorite("ok", true).unwrap();
    assert!(first.liked("ok") && !second.liked("ok"));
    assert!(first.begin_favorite("fail", true));
    assert!(first.send_favorite("fail", true).is_err());
    assert!(!first.liked("fail"));
    assert!(first.call("delete", "x", Value::Null, 0).is_err());
    logout(&a);
    assert!(first.call("list", "root", Value::Null, 0).is_err());
    assert!(second.call("list", "root", Value::Null, 0).is_ok());
    let restored = session(&mount("one")).unwrap();
    let result = restored.call("list", "root", Value::Null, 0).unwrap();
    assert_eq!(result["chosen"], "original");
    assert_eq!(result["saved"], "saved");
}
