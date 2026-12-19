//! Request policy shared by the music API and the streaming transport.
use super::*;
use plugins::Manifest;
use ureq::http::{HeaderMap, Method, Request, request::Builder};
pub(super) const FEATURES: &[&str] = &[
    "http.method",
    "http.json",
    "http.domain",
    "http.text",
    "stream.headers",
    "http.steps",
    "account.storage",
    "list.cursor",
    "stream.quality",
];

pub(super) fn hosts<'a>(manifest: &'a Manifest, role: &str) -> &'a [String] {
    if let Some(groups) = manifest
        .provider
        .as_ref()
        .and_then(|spec| spec.network.as_ref())
    {
        return &groups[role];
    }
    if role == "media" {
        manifest.domains.get(1..).unwrap_or_default()
    } else {
        &manifest.domains
    }
}

pub(super) fn primary(manifest: &Manifest) -> &str {
    hosts(manifest, "auth").first().map_or("", String::as_str)
}

pub(super) fn domain<'a>(
    plan: &Value,
    allowed: &'a [String],
    grants: &BTreeSet<String>,
) -> Result<&'a str> {
    let selected = match plan.get("domain") {
        Some(v) => allowed.iter().find(|s| Some(s.as_str()) == v.as_str()),
        None => allowed.first(),
    };
    selected
        .filter(|s| grants.contains(*s))
        .map(String::as_str)
        .ok_or_else(|| "请先声明并授权对应的接口域名".into())
}

#[derive(Default)]
pub(super) struct Cookies(BTreeMap<String, BTreeMap<String, String>>);
impl Cookies {
    pub(super) fn attach<T>(&self, domain: &str, request: &mut Request<T>) -> Result<()> {
        if let Some(jar) = self.0.get(domain).filter(|j| !j.is_empty()) {
            let value = jar
                .iter()
                .map(|(k, v)| format!("{k}={v}"))
                .collect::<Vec<_>>()
                .join("; ");
            request.headers_mut().insert("cookie", value.parse()?);
        }
        Ok(())
    }
    pub(super) fn record(&mut self, domain: &str, headers: &HeaderMap) {
        for h in headers.get_all("set-cookie") {
            if let Ok(v) = h.to_str()
                && let Some((k, val)) = v.split(';').next().and_then(|s| s.split_once('='))
                && !k.is_empty()
                && k.len() <= 128
                && val.len() < 4096
            {
                let jar = self.0.entry(domain.into()).or_default();
                if val.is_empty() {
                    jar.remove(k);
                } else if jar.len() < 48 || jar.contains_key(k) {
                    jar.insert(k.into(), val.into());
                }
            }
        }
    }
}

// Custom headers are opt-in per request. The host keeps control of transport
// and session headers so a provider cannot replace its cookies or framing.
fn request_headers(http: &Value) -> Result<Vec<(String, String)>> {
    let Some(value) = http.get("headers") else {
        return Ok(Vec::new());
    };
    let Some(headers) = value.as_object() else {
        return Err("无效的请求头".into());
    };
    if headers.len() > 8 {
        return Err("请求头过多".into());
    }
    const RESERVED: &[&str] = &[
        "host",
        "cookie",
        "content-length",
        "content-type",
        "connection",
        "transfer-encoding",
        "trailer",
        "te",
        "upgrade",
        "expect",
        "keep-alive",
        "accept-encoding",
        "proxy-authorization",
        "proxy-authenticate",
        "proxy-connection",
    ];
    let mut out = Vec::with_capacity(headers.len());
    for (name, value) in headers {
        let Some(text) = value.as_str() else {
            return Err("无效的请求头".into());
        };
        if name.is_empty()
            || name.len() > 64
            || !name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b))
            || RESERVED.contains(&name.to_ascii_lowercase().as_str())
            || text.len() > 1024
            || text.bytes().any(|b| (b < 0x20 && b != b'\t') || b == 0x7f)
        {
            return Err("无效的请求头".into());
        }
        out.push((name.clone(), text.to_owned()));
    }
    Ok(out)
}

fn with_headers(mut builder: Builder, plan: &Value) -> Result<Builder> {
    let mut seen = BTreeSet::new();
    for (key, value) in request_headers(plan)? {
        if !seen.insert(key.to_ascii_lowercase()) {
            return Err("重复的请求头".into());
        }
        builder = builder.header(key, value);
    }
    Ok(builder)
}

type ApiRequest = Request<Option<Vec<u8>>>;
pub(super) fn api_request(plan: &Value, domain: &str, writing: bool) -> Result<ApiRequest> {
    let path = plan["path"].as_str().ok_or("无效的接口地址")?;
    if !path.starts_with('/')
        || path.starts_with("//")
        || path.contains(['\\', '#'])
        || path.chars().any(char::is_control)
    {
        return Err("无效的接口路径".into());
    }
    if !matches!(plan.get("responseType"), None | Some(Value::String(_)))
        || !matches!(
            plan["responseType"].as_str(),
            None | Some("json" | "text" | "empty")
        )
    {
        return Err("不支持的响应格式".into());
    }
    let mut builder = with_headers(
        Request::builder().uri(format!("https://{domain}{path}")),
        plan,
    )?;
    let body = match (plan.get("body"), plan.get("json")) {
        (None, None) => None,
        (Some(Value::String(form)), None) => {
            builder = builder.header("Content-Type", "application/x-www-form-urlencoded");
            Some(form.as_bytes().to_vec())
        }
        (None, Some(json)) => {
            builder = builder.header("Content-Type", "application/json");
            Some(serde_json::to_vec(json)?)
        }
        _ => return Err("请求体应为表单字符串或 JSON，二者只能选一个".into()),
    };
    let method = match plan.get("method") {
        None if body.is_some() => Method::POST,
        None => Method::GET,
        Some(v) => {
            let name = v
                .as_str()
                .filter(|s| (1..=32).contains(&s.len()))
                .ok_or("无效的请求方法")?;
            Method::from_bytes(name.as_bytes())?
        }
    };
    if matches!(method, Method::TRACE | Method::CONNECT)
        || method.as_str().bytes().any(|b| b.is_ascii_lowercase())
    {
        return Err("不支持的请求方法".into());
    }
    if !writing
        && method.as_str() != "PROPFIND"
        && !matches!(
            method,
            Method::GET | Method::HEAD | Method::OPTIONS | Method::POST
        )
    {
        return Err("此操作未声明写入能力".into());
    }
    if body.is_some() && matches!(method, Method::GET | Method::HEAD) {
        return Err("GET 和 HEAD 不接受请求体".into());
    }
    Ok(builder.method(method).body(body)?)
}

pub(super) fn send(agent: &Agent, request: ApiRequest) -> Result<ureq::http::Response<ureq::Body>> {
    let (parts, body) = request.into_parts();
    match body {
        Some(bytes) => agent.run(Request::from_parts(parts, bytes)),
        None => agent.run(Request::from_parts(parts, ())),
    }
    .map_err(|_| "来源连接失败，请检查网络或登录状态".into())
}

pub(super) fn decode(plan: &Value, bytes: Vec<u8>) -> Result<Value> {
    if bytes.is_empty() {
        return Ok(Value::Null);
    }
    match plan["responseType"].as_str() {
        Some("text") => Ok(Value::String(String::from_utf8(bytes)?)),
        Some("empty") => Ok(Value::Null),
        _ => serde_json::from_slice(&bytes).map_err(|_| "来源未返回有效数据".into()),
    }
}

pub(super) fn media_request<'a>(
    stream: &Value,
    allowed: &'a [String],
    grants: &BTreeSet<String>,
) -> Result<(&'a str, Request<()>)> {
    let url = stream
        .as_str()
        .or_else(|| stream["url"].as_str())
        .ok_or("来源没有返回播放地址")?;
    let uri = url
        .parse::<ureq::http::Uri>()
        .map_err(|_| "无效的媒体地址")?;
    let host = uri.host().ok_or("无效的媒体域名")?;
    if uri.scheme_str() != Some("https")
        || !plugins::domain_name(host)
        || uri.authority().is_none_or(|a| a.as_str() != host)
        || url.contains(['#', '\\'])
    {
        return Err("无效的媒体地址".into());
    }
    let grant = allowed
        .iter()
        .find(|d| {
            grants.contains(*d)
                && (host == *d
                    || host
                        .strip_suffix(d.as_str())
                        .is_some_and(|s| s.ends_with('.')))
        })
        .ok_or("请在插件中授权媒体域名")?;
    let request = with_headers(Request::get(uri), stream)?.body(())?;
    Ok((grant, request))
}

/// Only an explicit continuation may trigger another request. No silent write retries.
pub(super) fn sequence(
    mut input: Value,
    mut script: impl FnMut(&Value) -> Result<Value>,
    mut exchange: impl FnMut(&Value) -> Result<(u16, Value)>,
) -> Result<Value> {
    let mut seen = BTreeSet::new();
    for step in 0..=4 {
        input["step"] = json!(step);
        let mut reply = script(&input)?;
        let Some(http) = reply.get("http") else {
            return Ok(reply);
        };
        if step == 4 || (step > 0 && input["state"].is_null()) {
            return Err("来源请求缺少续接状态或超过四步".into());
        }
        if let Some(state) = reply.get("state") {
            if serde_json::to_vec(state)?.len() > 2048 {
                return Err("来源续接状态过大".into());
            }
        }
        if !seen.insert(serde_json::to_vec(http)?) {
            return Err("来源重复请求了相同的接口参数".into());
        }
        let (status, body) = exchange(http)?;
        input["state"] = reply["state"].take();
        input["status"] = json!(status);
        input["response"] = body;
    }
    unreachable!()
}

#[cfg(test)]
mod tests;
