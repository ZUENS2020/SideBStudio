//! On-demand program binaries. ANGLE supplies the opaque keys and validates
//! binaries on link. Neither callback performs file I/O or depends on a window.
use glutin::display::{AsRawDisplay, Display, GlDisplay, RawDisplay};
use std::{collections::BTreeMap, ffi::c_void, sync::Mutex};

pub type Programs = BTreeMap<Vec<u8>, Vec<u8>>;
const MAX_KEY: usize = 64;
const MAX_VALUE: usize = 128 * 1024;
const LIMIT: usize = 512 * 1024;

struct Cache {
    // A binary can be queried for size first. Only release it once the
    // driver has actually copied it. Newly compiled programs wait for a
    // single background write, even if they appear long after startup.
    unread: Programs,
    pending: Programs,
    bytes: usize,
    schedule: fn(),
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

pub fn prime(entries: Programs, schedule: fn()) {
    if let Ok(mut slot) = CACHE.lock() {
        *slot = Some(Cache {
            unread: entries,
            pending: Programs::new(),
            bytes: 0,
            schedule,
        });
    }
}

pub fn take_pending() -> Programs {
    let Ok(mut slot) = CACHE.lock() else {
        return Programs::new();
    };
    let Some(cache) = slot.as_mut() else {
        return Programs::new();
    };
    cache.bytes = 0;
    std::mem::take(&mut cache.pending)
}

/// Preserve startup programs when a less common view fills the disk budget.
pub fn merge(mut entries: Programs, updates: Programs) -> Programs {
    let mut bytes: usize = entries.values().map(Vec::len).sum();
    for (key, blob) in updates {
        let size = bytes - entries.get(&key).map_or(0, Vec::len) + blob.len();
        if size <= LIMIT && (entries.len() < 128 || entries.contains_key(&key)) {
            entries.insert(key, blob);
            bytes = size;
        }
    }
    entries
}

// EGL_ANDROID_blob_cache callbacks run on arbitrary driver threads. The input
// spans belong to EGL and are valid only until the callback returns.
unsafe extern "C" fn store(k: *const u8, n: isize, v: *const u8, size: isize) {
    if k.is_null()
        || v.is_null()
        || !(1..=MAX_KEY as isize).contains(&n)
        || !(1..=MAX_VALUE as isize).contains(&size)
    {
        return;
    }
    let request = {
        let Ok(mut slot) = CACHE.lock() else { return };
        let Some(cache) = slot.as_mut() else { return };
        let key = unsafe { std::slice::from_raw_parts(k, n as usize) };
        let value = unsafe { std::slice::from_raw_parts(v, size as usize) };
        let bytes = cache.bytes - cache.pending.get(key).map_or(0, Vec::len) + value.len();
        if bytes > LIMIT || (cache.pending.len() >= 128 && !cache.pending.contains_key(key)) {
            return;
        }
        let first = cache.pending.is_empty();
        cache.unread.remove(key);
        cache.pending.insert(key.to_vec(), value.to_vec());
        cache.bytes = bytes;
        first.then_some(cache.schedule)
    };
    if let Some(schedule) = request {
        schedule();
    }
}

unsafe extern "C" fn load(k: *const u8, n: isize, out: *mut u8, capacity: isize) -> isize {
    if k.is_null() || !(1..=MAX_KEY as isize).contains(&n) {
        return 0;
    }
    let Ok(mut slot) = CACHE.lock() else { return 0 };
    let Some(cache) = slot.as_mut() else { return 0 };
    let key = unsafe { std::slice::from_raw_parts(k, n as usize) };
    let Some(bytes) = cache.unread.get(key).or_else(|| cache.pending.get(key)) else {
        return 0;
    };
    let len = bytes.len() as isize;
    // A null or short buffer is a size query. Never copy a partial binary.
    if !out.is_null() && capacity >= len {
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len()) };
        cache.unread.remove(key);
    }
    len
}

pub(super) fn attach(display: &Display) {
    let RawDisplay::Egl(egl) = display.raw_display() else {
        return;
    };
    if !CACHE.lock().is_ok_and(|slot| slot.is_some()) {
        return;
    }
    type Set = unsafe extern "C" fn(*const u8, isize, *const u8, isize);
    type Get = unsafe extern "C" fn(*const u8, isize, *mut u8, isize) -> isize;
    type Register = unsafe extern "system" fn(*const c_void, Set, Get);
    let ptr = display.get_proc_address(c"eglSetBlobCacheFuncsANDROID");
    if !ptr.is_null() {
        // This renderer uses a single EGL display. EGL permits one registration.
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| unsafe {
            let register = std::mem::transmute::<*const c_void, Register>(ptr);
            register(egl.cast(), store, load);
        });
    }
}
