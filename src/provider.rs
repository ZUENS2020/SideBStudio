//! Lazy API 2 music source. Scripts perform pure transformations. Host owns HTTP.
use crate::{
    media::Result,
    plugins::{self, Kind, Plugin},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{Arc, LazyLock, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use ureq::{
    Agent,
    unversioned::{
        resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver},
        transport::{DefaultConnector, NextTimeout},
    },
};

#[derive(Debug)]
struct PublicDns;
impl Resolver for PublicDns {
    fn resolve(
        &self,
        uri: &ureq::http::Uri,
        config: &ureq::config::Config,
        timeout: NextTimeout,
    ) -> std::result::Result<ResolvedSocketAddrs, ureq::Error> {
        let addresses = DefaultResolver::default().resolve(uri, config, timeout)?;
        let mut allowed = self.empty();
        for addr in addresses.iter() {
            if let std::net::IpAddr::V4(ip) = addr.ip() {
                let [a, b, _, _] = ip.octets();
                if !ip.is_private()
                    && !ip.is_loopback()
                    && !ip.is_link_local()
                    && !ip.is_documentation()
                    && a != 0
                    && a < 224
                    && !(a == 100 && (64..128).contains(&b))
                    && !(a == 198 && (18..20).contains(&b))
                    && !(a == 192 && b == 0)
                {
                    allowed.push(*addr);
                }
            }
        }
        if allowed.is_empty() {
            return Err(ureq::Error::HostNotFound);
        }
        Ok(allowed)
    }
}
fn agent(seconds: u64) -> Agent {
    let config = Agent::config_builder()
        .user_agent(concat!("SideB/", env!("CARGO_PKG_VERSION")))
        .https_only(true)
        .proxy(None)
        .max_redirects(0)
        .allow_non_standard_methods(true)
        .timeout_global(Some(Duration::from_secs(seconds)))
        .build();
    Agent::with_parts(config, DefaultConnector::default(), PublicDns)
}

pub const PREFIX: &str = "sideb-source:";
type Sessions = BTreeMap<String, Arc<Session>>;
static SESSIONS: LazyLock<Mutex<Sessions>> = LazyLock::new(Default::default);
pub struct Session {
    runtime_scope: u64,
    plugin: Plugin,
    directory: Option<directory::Directory>,
    installation: std::sync::OnceLock<String>,
    account: String,
    jar: Mutex<Cookies>,
    prefs: Preferences,
    pending: Mutex<BTreeSet<String>>,
    likes: Mutex<BTreeSet<String>>,
    api: Agent,
    pub name: String,
}
pub fn session(key: &str) -> Option<Arc<Session>> {
    SESSIONS.lock().ok()?.get(key).cloned()
}
pub fn accounts() -> Vec<(String, String)> {
    SESSIONS
        .lock()
        .unwrap()
        .iter()
        .map(|(key, s)| (key.clone(), s.name.clone()))
        .collect()
}
pub fn revoke(plugin_id: &str) {
    plugins::runtime::invalidate(plugin_id);
    if let Some(registry) = LazyLock::get(&SESSIONS) {
        registry.lock().unwrap().retain(|_, s| s.id() != plugin_id);
    }
}
pub fn shutdown() {
    plugins::runtime::shutdown();
    if let Some(registry) = LazyLock::get(&SESSIONS) {
        registry.lock().unwrap().clear();
    }
}
pub fn logout(key: &str) {
    if let Some(session) = SESSIONS.lock().unwrap().remove(key) {
        plugins::runtime::disconnect(plugins::runtime::Route::Music(session.runtime_scope));
    }
}
pub fn split(path: &str) -> Option<(&str, &str)> {
    path.strip_prefix(PREFIX)?.rsplit_once('/')
}
pub fn active(id: &str) -> Option<Plugin> {
    plugins::current()
        .iter()
        .find(|p| p.info.kind == Kind::Provider && p.active() && p.info.id == id)
        .cloned()
}
pub fn safe_id(value: &str) -> bool {
    (1..=128).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
}
mod directory;
mod network;
mod preferences;
use crate::source_queue::Cursor;
use network::{Cookies, hosts, primary};
use preferences::Preferences;
// Requests share a stable installation identifier. Scope it to the plugin and
// its API origin so unrelated providers cannot correlate installations.
fn installation_id(home: &std::path::Path, plugin: &str, origin: &str) -> Result<String> {
    use sha2::{Digest, Sha256};
    use std::io::Write;
    let dir = home.join("ProviderIdentities");
    std::fs::create_dir_all(&dir)?;
    let key = Sha256::digest(format!("{plugin}\0{origin}"));
    let path = dir.join(format!("{key:x}"));
    if !path.try_exists()? {
        let mut file = tempfile::NamedTempFile::new_in(dir)?;
        write!(file, "{:032x}", rand::random::<u128>())?;
        if let Err(e) = file.persist_noclobber(&path)
            && e.error.kind() != std::io::ErrorKind::AlreadyExists
        {
            return Err(e.error.into());
        }
    }
    let meta = path.symlink_metadata()?;
    if !meta.is_file() || meta.len() != 32 {
        return Err("来源安装标识无效".into());
    }
    let id = std::fs::read_to_string(path)?;
    if id.len() != 32 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err("来源安装标识无效".into());
    }
    Ok(id)
}
#[test]
fn installation_is_stable_and_scoped() {
    let home = tempfile::tempdir().unwrap();
    let id = |plugin, origin| installation_id(home.path(), plugin, origin).unwrap();
    let first = id("music", "example.org");
    assert_eq!(first, id("music", "example.org"));
    assert_ne!(first, id("other", "example.org"));
    assert_ne!(first, id("music", "other.org"));
}
impl Session {
    pub fn new(id: &str) -> Result<Self> {
        let plugin = active(id).ok_or("请启用来源插件")?;
        if !plugin.info.domains.is_empty() && !plugin.grants().contains(primary(&plugin.info)) {
            return Err("请先在插件的联网权限中允许访问账号域名".into());
        }
        Ok(Self {
            runtime_scope: rand::random(),
            plugin,
            directory: None,
            installation: Default::default(),
            pending: Mutex::default(),
            likes: Mutex::default(),
            jar: Mutex::default(),
            prefs: Preferences::default(),
            api: agent(12),
            account: String::new(),
            name: String::new(),
        })
    }
    pub fn vfs(&self) -> Option<&plugins::layout::Vfs> {
        self.plugin.info.provider.as_ref()?.vfs.as_deref()
    }
    pub fn attach_directory(&mut self, path: &std::path::Path) -> Result<Value> {
        if !self.account.is_empty() || self.vfs().is_none_or(|v| v.backend != "directory") {
            return Err("未声明文件夹挂载".into());
        }
        self.directory = Some(directory::Directory::new(path)?);
        Ok(
            json!({"account":format!("dir-{:016x}",rand::random::<u64>()),"title":path.file_name().unwrap_or_default().to_string_lossy()}),
        )
    }
    pub(crate) fn file(&self, key: &str) -> Result<Option<std::fs::File>> {
        self.check()?;
        self.directory.as_ref().map(|d| d.file(key)).transpose()
    }
    pub fn liked(&self, id: &str) -> bool {
        self.likes.lock().unwrap().contains(id)
    }
    pub fn begin_favorite(&self, id: &str, value: bool) -> bool {
        let mut pending = self.pending.lock().unwrap();
        if !pending.insert(id.into()) {
            return false;
        }
        self.set_like(id, value);
        true
    }
    pub fn send_favorite(&self, id: &str, value: bool) -> Result<()> {
        let result = self.call("favorite", id, json!(value), 0);
        let mut pending = self.pending.lock().unwrap();
        pending.remove(id);
        if result.as_ref().is_ok_and(|reply| reply["applied"] == true) {
            return Ok(());
        }
        self.set_like(id, !value);
        result?;
        Err("红心未获确认，请刷新核对".into())
    }
    pub fn record(&self, id: &str, liked: bool) {
        let pending = self.pending.lock().unwrap();
        if !pending.contains(id) {
            self.set_like(id, liked);
        }
    }
    fn set_like(&self, id: &str, liked: bool) {
        let mut likes = self.likes.lock().unwrap();
        if liked {
            likes.insert(id.into());
        } else {
            likes.remove(id);
        }
    }
    pub fn id(&self) -> &str {
        &self.plugin.info.id
    }
    pub fn allows(&self, op: &str) -> bool {
        self.plugin
            .info
            .provider
            .as_ref()
            .is_some_and(|spec| spec.actions.iter().any(|a| a == op))
    }
    pub fn mount(mut self, profile: &Value) -> Result<String> {
        self.check()?;
        let account = profile["account"]
            .as_str()
            .filter(|s| safe_id(s))
            .ok_or("来源未确认账号")?;
        if self.vfs().is_some_and(|v| v.backend == "directory") && self.directory.is_none() {
            return Err("请先选择文件夹".into());
        }
        self.prefs = Preferences::load(
            &crate::platform::home(),
            self.id(),
            primary(&self.plugin.info),
            account,
            profile,
        )?;
        self.account = account.into();
        self.name = format!(
            "{} · {}",
            self.plugin.info.name,
            profile["title"].as_str().unwrap_or(account)
        );
        let key = format!("{}/{}", self.id(), account);
        let replaced = SESSIONS.lock().unwrap().insert(key.clone(), Arc::new(self));
        if let Some(old) = replaced {
            plugins::runtime::disconnect(plugins::runtime::Route::Music(old.runtime_scope));
        }
        Ok(key)
    }
    fn check(&self) -> Result<()> {
        self.check_domain(primary(&self.plugin.info))
    }
    fn check_domain(&self, domain: &str) -> Result<()> {
        let grants = self.plugin.grants();
        if active(self.id()).is_none_or(|p| p.info != self.plugin.info)
            || (!self.plugin.info.domains.is_empty()
                && (!grants.contains(primary(&self.plugin.info)) || !grants.contains(domain)))
        {
            return Err("插件或授权已变更，请重新连接".into());
        }
        if !self.account.is_empty()
            && session(&format!("{}/{}", self.id(), self.account))
                .is_none_or(|s| !std::ptr::eq(s.as_ref(), self))
        {
            return Err("账号已断开".into());
        }
        Ok(())
    }
    fn transform(&self, input: &Value) -> Result<Value> {
        let all = plugins::current();
        let worker = self
            .plugin
            .info
            .javascript(&all)
            .ok_or("请启用 JavaScript 引擎")?;
        let payload = json!({"source":self.plugin.script_text()?,"input":input,"grants":[]});
        let data = serde_json::to_vec(&payload)?;
        if data.len() > 8 * 1024 * 1024 {
            return Err("来源响应超出上限".into());
        }
        let raw = plugins::runtime::invoke(
            worker,
            &self.plugin,
            plugins::runtime::Route::Music(self.runtime_scope),
            data,
            input["op"] == "list",
            Duration::from_secs(6),
        )?;
        let reply: Value = serde_json::from_slice(&raw)?;
        if let Some(msg) = reply["error"].as_str() {
            return Err(msg.to_owned().into());
        }
        Ok(reply)
    }
    pub fn call(&self, op: &str, target: &str, value: Value, offset: usize) -> Result<Value> {
        self.run(
            op,
            target,
            value,
            &Cursor {
                offset,
                token: None,
            },
        )
    }
    pub fn list(&self, key: &str, cursor: &Cursor) -> Result<Value> {
        if let Some(dir) = &self.directory {
            self.check()?;
            return dir.list(key, cursor.offset);
        }
        self.run("list", key, Value::Null, cursor)
    }
    pub fn quality_title(&self) -> Option<String> {
        self.prefs.title()
    }
    pub fn cycle_quality(&self) -> Result<()> {
        self.check()?;
        self.prefs.cycle()
    }
    fn run(&self, op: &str, target: &str, value: Value, cursor: &Cursor) -> Result<Value> {
        self.check()?;
        if self.plugin.info.domains.is_empty() {
            return Err("本地挂载不接受网络操作".into());
        }
        let writing = !matches!(
            op,
            "login" | "poll" | "account" | "list" | "favorites" | "resolve"
        );
        if !self.account.is_empty() && matches!(op, "login" | "poll") {
            return Err("账号已连接".into());
        }
        if writing && self.account.is_empty() {
            return Err("请先连接账号".into());
        }
        if writing && !self.allows(op) {
            return Err("来源不支持此操作".into());
        }
        let mut input = json!({
            "api":2, "protocol":1, "features":network::FEATURES, "op":op, "target":target,
            "value":value, "offset":cursor.offset,"cursor":cursor.token,"limit":crate::source_queue::MAX_PAGE, "account":self.account,
            "time":SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as u64
        });
        if self.installation.get().is_none() {
            let id = installation_id(
                &crate::platform::home(),
                self.id(),
                primary(&self.plugin.info),
            )?;
            let _ = self.installation.set(id);
        }
        input["client"] = json!({
            "name": "SideB", "version": env!("CARGO_PKG_VERSION"),
            "os": std::env::consts::OS, "installation": self.installation.get(),
            "requestId": format!("{}_{:016x}", input["time"], rand::random::<u64>())
        });
        let sessions = self
            .plugin
            .info
            .javascript(&plugins::current())
            .is_some_and(|j| j.info.session_protocol == Some(1));
        input["replyBytes"] = json!(if sessions && op == "list" {
            65536
        } else {
            8192
        });
        self.prefs.populate(&mut input);
        let result = network::sequence(
            input,
            |v| self.transform(v),
            |http| self.exchange(op, http, writing),
        )?;
        if let Some(patch) = result.get("store") {
            self.check()?;
            self.prefs.patch(patch)?;
        }
        Ok(result)
    }
    fn exchange(&self, op: &str, http: &Value, writing: bool) -> Result<(u16, Value)> {
        let role = match op {
            "login" | "poll" | "account" => "auth",
            "list" | "favorites" | "resolve" => "catalog",
            _ => "write",
        };
        let grant = self.plugin.grants();
        let domain = network::domain(http, hosts(&self.plugin.info, role), &grant)?;
        let mut request = network::api_request(http, domain, writing)?;
        self.jar.lock().unwrap().attach(domain, &mut request)?;
        self.check_domain(domain)?;
        let response = network::send(&self.api, request)?;
        let status = response.status();
        if !status.is_success() {
            return Err("来源拒绝请求".into());
        }
        self.check_domain(domain)?;
        if self.account.is_empty() {
            self.jar.lock().unwrap().record(domain, response.headers());
        }
        let body = response
            .into_body()
            .with_config()
            .limit(4 * 1024 * 1024)
            .read_to_vec()?;
        self.check_domain(domain)?;
        Ok((status.as_u16(), network::decode(http, body)?))
    }
    pub fn validate_qr(&self, text: &str) -> bool {
        let grants = self.plugin.grants();
        valid_qr_origin(text, hosts(&self.plugin.info, "auth"), &grants)
    }
}
fn valid_qr_origin(text: &str, domains: &[String], grants: &BTreeSet<String>) -> bool {
    if text.len() > 512 || text.contains(['\\', '#']) {
        return false;
    }
    let Ok(uri) = text.parse::<ureq::http::Uri>() else {
        return false;
    };
    let Some(host) = uri.host() else { return false };
    uri.scheme_str() == Some("https")
        && uri.authority().is_some_and(|a| a.as_str() == host)
        && domains.iter().any(|d| d == host)
        && grants.contains(host)
}
#[test]
fn qr_requires_exact_approved_https_origin() {
    let domains = vec!["api.example.org".to_string(), "example.org".to_string()];
    let mut grants = BTreeSet::from([domains[0].clone()]);
    assert!(!valid_qr_origin(
        "https://example.org/login",
        &domains,
        &grants
    ));
    grants.insert(domains[1].clone());
    assert!(valid_qr_origin(
        "https://example.org/login?key=a",
        &domains,
        &grants
    ));
    for url in [
        "http://example.org/login",
        "https://example.org.evil.test/",
        "https://a@example.org/",
        "https://example.org:443/",
        "https://example.org/#login",
    ] {
        assert!(!valid_qr_origin(url, &domains, &grants));
    }
}

pub(crate) fn media_response(
    path: &str,
    cancel: &crate::streaming::Cancel,
) -> Result<ureq::http::Response<ureq::Body>> {
    cancel.check()?;
    let (mount, id) = split(path).ok_or("曲目引用错误")?;
    let source = session(mount).ok_or("请先连接音乐来源")?;
    let value = source.call("resolve", id, Value::Null, 0)?;
    let grants = source.plugin.grants();
    let (domain, request) = network::media_request(
        &value["stream"],
        hosts(&source.plugin.info, "media"),
        &grants,
    )?;
    cancel.check()?;
    let response = agent(30).run(request).map_err(|_| "媒体连接失败")?;
    if !response.status().is_success() {
        return Err("媒体暂不可用".into());
    }
    source.check_domain(domain)?;
    cancel.check()?;
    Ok(response)
}
