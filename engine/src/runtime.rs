//! Bounded lazy pool for offline UI calls and pure music-response mappings.
//! No worker process, timer or thread exists until the first script event.
use super::*;
#[path = "runtime_metrics.rs"]
mod metrics;
pub use metrics::{Metrics, QueueEvent, metrics, queue_event};
use std::{
    collections::VecDeque,
    process::Child,
    sync::{
        Condvar, LazyLock, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

const MAX_ACTIVE: usize = 2;
const IDLE: Duration = Duration::from_secs(5);
const MAX_CALLS: u32 = 256;
const INPUT_LIMIT: usize = 8 * 1024 * 1024;

#[derive(Copy, Clone, PartialEq, Eq)]
pub enum Route {
    Ui,
    Music(u64),
}

struct Call {
    payload: Vec<u8>,
    limit: usize,
    result: mpsc::SyncSender<io::Result<Vec<u8>>>,
}

struct Worker {
    scope: Route,
    engine: Plugin,
    owner: Plugin,
    proc: Process,
    calls: mpsc::SyncSender<Call>,
    used: Instant,
    count: u32,
    busy: bool,
}

fn exchange(
    mut stdin: impl Write,
    mut stdout: impl Read,
    seq: u32,
    call: &Call,
) -> io::Result<Vec<u8>> {
    let mut header = [0u8; 8];
    header[..4].copy_from_slice(&seq.to_le_bytes());
    header[4..].copy_from_slice(&(call.payload.len() as u32).to_le_bytes());
    stdin.write_all(&header)?;
    stdin.write_all(&call.payload)?;
    stdin.flush()?;
    stdout.read_exact(&mut header)?;
    let size = u32::from_le_bytes(header[4..].try_into().unwrap()) as usize;
    if header[..4] != seq.to_le_bytes() || size == 0 || size > call.limit {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "脚本响应编号或长度无效",
        ));
    }
    let mut data = vec![0; size];
    stdout.read_exact(&mut data)?;
    Ok(data)
}

#[derive(Default)]
struct Control {
    child: Mutex<Option<Child>>,
    cancelled: AtomicBool,
}
type Process = Arc<Control>;
fn stop(proc: &Process) {
    proc.cancelled.store(true, Ordering::Release);
    if let Some(child) = proc.child.lock().unwrap().as_mut() {
        let _ = child.kill();
    }
}

/// All hashing, process creation and pipe IO happen outside the pool lock.
fn serve(engine: Plugin, scope: Route, handle: Process, rx: mpsc::Receiver<Call>) {
    let arg = match scope {
        Route::Ui => "session-ui",
        Route::Music(_) => "session-map",
    };
    let launch = || -> Result<Child> {
        let mut command = engine.command()?;
        if handle.cancelled.load(Ordering::Acquire) {
            return Err("已撤销".into());
        }
        Ok(command
            .arg(arg)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()?)
    };
    match launch() {
        Ok(mut child) => {
            let mut stdin = child.stdin.take().unwrap();
            let mut stdout = child.stdout.take().unwrap();
            *handle.child.lock().unwrap() = Some(child);
            for seq in 1..=MAX_CALLS {
                let Ok(call) = rx.recv_timeout(IDLE) else {
                    break;
                };
                if handle.cancelled.load(Ordering::Acquire) {
                    break;
                }
                let reply = exchange(&mut stdin, &mut stdout, seq, &call);
                let failed = reply.is_err();
                if call.result.send(reply).is_err() || failed {
                    break;
                }
            }
            stop(&handle);
            if let Some(mut child) = handle.child.lock().unwrap().take() {
                let _ = child.wait();
            }
        }
        Err(e) => {
            if let Ok(call) = rx.recv_timeout(IDLE) {
                let _ = call.result.send(Err(io::Error::other(e.to_string())));
            }
        }
    }
    POOL.entries
        .lock()
        .unwrap()
        .retain(|w| w.busy || !Arc::ptr_eq(&w.proc, &handle));
    POOL.ready.notify_all();
}
impl Worker {
    fn start(engine: &Plugin, owner: &Plugin, scope: Route) -> Result<Self> {
        let proc = Process::default();
        let handle = proc.clone();
        let (calls, rx) = mpsc::sync_channel::<Call>(1);
        let launch = engine.clone();
        std::thread::Builder::new()
            .name("sideb-script-io".into())
            .spawn(move || serve(launch, scope, handle, rx))?;
        Ok(Self {
            scope,
            engine: engine.clone(),
            owner: owner.clone(),
            proc,
            calls,
            used: Instant::now(),
            count: 0,
            busy: false,
        })
    }
    fn matches(&self, engine: &Plugin, owner: &Plugin, scope: Route) -> bool {
        self.scope == scope
            && self.owner.dir == owner.dir
            && self.engine.dir == engine.dir
            && self.owner.info == owner.info
            && self.engine.info == engine.info
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        stop(&self.proc)
    }
}

struct Waiting {
    engine: String,
    owner: String,
    scope: Route,
    cancelled: Arc<AtomicBool>,
}

#[derive(Default)]
struct Pool {
    // Always acquire entries before waiting. Only allocate on contention.
    waiting: Mutex<Vec<Waiting>>,
    entries: Mutex<VecDeque<Worker>>,
    ready: Condvar,
}
static POOL: LazyLock<Pool> = LazyLock::new(Pool::default);

/// Local replacement, permission revocation and logout only retire affected sessions.
pub fn invalidate(id: &str) {
    retire(|_, engine, owner| engine == id || owner == id);
    metrics::forget(id);
}
fn retire(affected: impl Fn(Route, &str, &str) -> bool) {
    if let Some(pool) = LazyLock::get(&POOL) {
        let mut workers = pool.entries.lock().unwrap();
        workers.retain(|w| !affected(w.scope, &w.engine.info.id, &w.owner.info.id));
        for w in pool
            .waiting
            .lock()
            .unwrap()
            .iter()
            .filter(|w| affected(w.scope, &w.engine, &w.owner))
        {
            w.cancelled.store(true, Ordering::Release);
        }
        pool.ready.notify_all();
    }
}
pub fn disconnect(scope: Route) {
    retire(|route, _, _| route == scope);
}
pub fn shutdown() {
    retire(|_, _, _| true);
}

pub fn invoke(
    engine: &Plugin,
    owner: &Plugin,
    scope: Route,
    payload: Vec<u8>,
    list: bool,
    timeout: Duration,
) -> Result<Vec<u8>> {
    if !engine.active()
        || engine.info.kind != Kind::Javascript
        || !owner.active()
        || !owner.info.script()
        || payload.len() > INPUT_LIMIT
        || payload.is_empty()
    {
        return Err("无效脚本请求".into());
    }
    let start = Instant::now();
    let mut launched = false;
    let reply = if engine.info.session_protocol != Some(1) {
        let kind = if scope == Route::Ui { "ui" } else { "run" };
        launched = true;
        engine.request(&[kind], payload, 8192, timeout)
    } else {
        pooled(
            engine,
            owner,
            scope,
            payload,
            list,
            start + timeout,
            &mut launched,
        )
    };
    let elapsed = start.elapsed();
    metrics::sampled(
        &owner.info.id,
        elapsed,
        scope != Route::Ui,
        launched,
        reply.is_err(),
        reply.is_err() && elapsed >= timeout,
    );
    reply
}

fn pooled(
    engine: &Plugin,
    owner: &Plugin,
    scope: Route,
    payload: Vec<u8>,
    list: bool,
    deadline: Instant,
    launched: &mut bool,
) -> Result<Vec<u8>> {
    let limit = if list && scope != Route::Ui {
        65536
    } else {
        8192
    };
    let (result, rx) = mpsc::sync_channel(1);
    let pool = &*POOL;
    let mut workers = pool.entries.lock().unwrap();
    let proc = loop {
        if Instant::now() >= deadline {
            return Err("脚本等待超时".into());
        }
        workers.retain(|w| {
            w.busy
                || (w.count < MAX_CALLS
                    && w.used.elapsed() < IDLE - Duration::from_millis(250)
                    && !w.proc.cancelled.load(Ordering::Acquire))
        });
        if let Some(i) = workers
            .iter()
            .position(|w| !w.busy && w.matches(engine, owner, scope))
        {
            let mut worker = workers.remove(i).unwrap();
            worker.count += 1;
            worker.busy = true;
            worker
                .calls
                .send(Call {
                    payload,
                    limit,
                    result,
                })
                .map_err(|_| "脚本进程已退出")?;
            let proc = worker.proc.clone();
            workers.push_back(worker);
            break proc;
        }
        if workers.len() == MAX_ACTIVE {
            if let Some(i) = workers.iter().position(|w| !w.busy) {
                workers.remove(i);
            } else {
                let cancelled = Arc::new(AtomicBool::new(false));
                {
                    let mut waiters = pool.waiting.lock().unwrap();
                    if waiters.len() >= 24 {
                        return Err("脚本请求过多".into());
                    }
                    waiters.push(Waiting {
                        engine: engine.info.id.clone(),
                        owner: owner.info.id.clone(),
                        scope,
                        cancelled: cancelled.clone(),
                    });
                }
                let (next, status) = pool
                    .ready
                    .wait_timeout(workers, deadline.saturating_duration_since(Instant::now()))
                    .unwrap();
                pool.waiting
                    .lock()
                    .unwrap()
                    .retain(|w| !Arc::ptr_eq(&w.cancelled, &cancelled));
                if cancelled.load(Ordering::Acquire) {
                    return Err("脚本请求已撤销".into());
                }
                if status.timed_out() {
                    return Err("脚本繁忙，请稍后再试".into());
                }
                workers = next;
                continue;
            }
        }
        *launched = true;
        workers.push_back(Worker::start(engine, owner, scope)?);
    };
    drop(workers);
    let reply = rx.recv_timeout(deadline.saturating_duration_since(Instant::now()));
    let mut workers = pool.entries.lock().unwrap();
    if let Some(i) = workers.iter().position(|w| Arc::ptr_eq(&w.proc, &proc)) {
        if matches!(reply, Ok(Ok(_)))
            && workers[i].count < MAX_CALLS
            && !proc.cancelled.load(Ordering::Acquire)
        {
            workers[i].busy = false;
            workers[i].used = Instant::now();
        } else {
            workers.remove(i);
        }
    } else {
        return Err("脚本会话已失效".into());
    }
    pool.ready.notify_one();
    reply
        .map_err(|_| "脚本调用超时或已中止")?
        .map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reject_wrong_sequence_and_oversized_result_before_allocating() {
        let (result, _rx) = mpsc::sync_channel(1);
        let call = Call {
            payload: b"{}".to_vec(),
            limit: 3,
            result,
        };
        let mut frame = [1, 0, 0, 0, 2, 0, 0, 0, b'{', b'}'];
        assert_eq!(exchange(Vec::new(), &frame[..], 1, &call).unwrap(), b"{}");
        assert!(exchange(Vec::new(), &frame[..], 2, &call).is_err());
        frame[4] = 4;
        assert!(exchange(Vec::new(), &frame[..], 1, &call).is_err());
    }
}
