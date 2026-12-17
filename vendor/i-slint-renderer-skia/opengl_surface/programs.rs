//! First-frame program binaries. ANGLE supplies the opaque keys and validates
//! binaries on link. Neither callback performs file I/O or depends on a window.
use glutin::display::{AsRawDisplay, Display, GlDisplay, RawDisplay};
use std::{collections::BTreeMap, ffi::c_void, sync::Mutex};

pub type Programs = BTreeMap<Vec<u8>, Vec<u8>>;
const MAX_KEY: usize = 64;
const MAX_VALUE: usize = 128 * 1024;
const LIMIT: usize = 512 * 1024;

#[derive(Default)]
struct Cache {
    entries: Programs,
    bytes: usize,
    dirty: bool,
}

static CACHE: Mutex<Option<Cache>> = Mutex::new(None);

pub fn prime(entries: Programs) {
    let mut cache = Cache::default();
    for (key, value) in entries {
        if !cache.insert(&key, &value) {
            cache = Cache::default();
            break;
        }
    }
    if let Ok(mut slot) = CACHE.lock() {
        *slot = Some(cache);
    }
}

/// Drop all CPU-side copies after startup. Only changed entries need a disk write.
pub fn finish() -> Option<Programs> {
    let cache = CACHE.lock().ok()?.take()?;
    cache.dirty.then_some(cache.entries)
}

impl Cache {
    fn insert(&mut self, key: &[u8], value: &[u8]) -> bool {
        if !(1..=MAX_KEY).contains(&key.len()) || !(1..=MAX_VALUE).contains(&value.len()) {
            return false;
        }
        let old = self.entries.get(key);
        let bytes = self.bytes - old.map_or(0, Vec::len) + value.len();
        if bytes > LIMIT || (old.is_none() && self.entries.len() >= 128) {
            return false;
        }
        self.entries.insert(key.to_vec(), value.to_vec());
        self.bytes = bytes;
        true
    }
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
    if let Ok(mut slot) = CACHE.lock()
        && let Some(cache) = slot.as_mut()
    {
        let key = unsafe { std::slice::from_raw_parts(k, n as usize) };
        let value = unsafe { std::slice::from_raw_parts(v, size as usize) };
        if cache.insert(key, value) {
            cache.dirty = true;
        }
    }
}

unsafe extern "C" fn load(k: *const u8, n: isize, out: *mut u8, capacity: isize) -> isize {
    if k.is_null() || !(1..=MAX_KEY as isize).contains(&n) {
        return 0;
    }
    let Ok(slot) = CACHE.lock() else { return 0 };
    let Some(cache) = slot.as_ref() else { return 0 };
    let key = unsafe { std::slice::from_raw_parts(k, n as usize) };
    let Some(bytes) = cache.entries.get(key) else {
        return 0;
    };
    // A null or short buffer is a size query. Never copy a partial binary.
    if !out.is_null() && capacity >= bytes.len() as isize {
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), out, bytes.len()) };
    }
    bytes.len() as isize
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
