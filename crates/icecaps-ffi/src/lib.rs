// SPDX-License-Identifier: LGPL-2.1-or-later
//! IceCaps C ABI (`libicecaps.so.1`, header `include/icecaps.h`): AudioCaps, DisplayCaps and
//! InputCaps in one library, plus one probe over all three.
//!
//! Design (`docs/design/P2-bundle.md`):
//! - The three libraries' FFI crates are linked in as rlibs, so their C APIs (`ac_*`, `dc_*`,
//!   `inc_*`) are exported from this library unchanged, beside the `icecaps_*` calls below.
//! - This crate uses the libraries **only through those C functions**: the bundle depends on what
//!   the libraries promise apps (their ABI v1), not on their Rust internals.
//! - Conventions are the libraries': `char *` results are owned (free with
//!   [`icecaps_string_free`]), `const` results are borrowed from their handle, NULL plus
//!   [`icecaps_last_error`] on failure, NULL ignored by frees.
//!
//! This is the bundle's only crate with `unsafe`; it holds no logic beyond marshalling.

#![allow(unsafe_code)]

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use audiocaps::{AcContext, AcSnapshot};
use displaycaps::{DcContext, DcSnapshot};
use icecaps_rules::sections::{self, PARTS, Section};
use inputcaps::{IncContext, IncSnapshot};
use serde_json::Value;

/// IceCaps' version: the crate's, or `ICECAPS_VERSION` at build time, which a preview build sets to
/// `1.0.0-preview.<N>.g<commit>` (`.github/workflows/preview.yml`) so nobody takes it for a release.
pub const VERSION: &str = match option_env!("ICECAPS_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};

/// ABI version of `libicecaps.so.1`. Keep in step with build.rs and `include/icecaps.h`.
pub const ICECAPS_ABI_VERSION: u32 = 1;

/// Schema id of the combined snapshot (`schema/icecaps-snapshot-v1.schema.json`).
pub const SCHEMA: &str = "icecaps-snapshot-v1";

/// The libraries inside this build and their pinned versions, as `Cargo.lock` records them
/// (checked by a test). An IceCaps release names exactly these. The combined snapshot reports each
/// version from the library's own `ac_version()`, `dc_version()` and `inc_version()`.
pub const LIBRARIES: [(&str, &str); 3] = [
    ("audiocaps", "1.1.7"),
    ("displaycaps", "1.1.2"),
    ("inputcaps", "1.1.2"),
];

thread_local! {
    static LAST_ERROR: RefCell<CString> = RefCell::new(CString::default());
}

fn set_error(msg: impl Into<String>) {
    let msg = msg.into().replace('\0', " ");
    LAST_ERROR.with(|e| *e.borrow_mut() = CString::new(msg).unwrap_or_default());
}

fn owned(s: String) -> *mut c_char {
    CString::new(s).map_or(std::ptr::null_mut(), CString::into_raw)
}

/// Reads a borrowed C string from one of the libraries.
///
/// # Safety
/// `p` must be NULL or a valid NUL-terminated string.
unsafe fn text(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    // SAFETY: caller guarantee.
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

/// Takes ownership of a string one of the libraries returned and frees it with `free`.
///
/// # Safety
/// `p` must be NULL or a string from the library whose `*_string_free` is `free`.
unsafe fn take(p: *mut c_char, free: unsafe extern "C" fn(*mut c_char)) -> Option<String> {
    if p.is_null() {
        return None;
    }
    // SAFETY: caller guarantee; freed once below.
    let s = unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned();
    // SAFETY: `p` came from this library.
    unsafe { free(p) };
    Some(s)
}

/// # Safety
/// `p` must be NULL or a valid NUL-terminated string.
unsafe fn cstr<'a>(p: *const c_char) -> Option<&'a str> {
    if p.is_null() {
        return None;
    }
    // SAFETY: caller guarantee.
    unsafe { CStr::from_ptr(p) }.to_str().ok()
}

/// A bundle context: one context per library (NULL where a fixture leaves a library out).
pub struct IcecapsContext {
    audio: *mut AcContext,
    display: *mut DcContext,
    input: *mut IncContext,
    generation: AtomicU64,
}

impl Drop for IcecapsContext {
    fn drop(&mut self) {
        // SAFETY: each pointer is NULL or a context from its library, owned by this handle.
        unsafe {
            audiocaps::ac_context_free(self.audio);
            displaycaps::dc_context_free(self.display);
            inputcaps::inc_context_free(self.input);
        }
    }
}

/// A combined snapshot: the three libraries' snapshots, as they are, plus the bundle's own part.
pub struct IcecapsSnapshot {
    generation: u64,
    audio: *mut AcSnapshot,
    display: *mut DcSnapshot,
    input: *mut IncSnapshot,
    json: String,
    links: String,
    parts: [Option<String>; 3],
}

// What `icecaps.h` promises about threads, checked when this is compiled: a context may move between
// threads, and several threads may read one snapshot. The handles hold raw pointers, so the compiler
// says nothing about them by itself.
const _: () = {
    const fn moves<T: Send>() {}
    const fn read_together<T: Send + Sync>() {}
    moves::<AcContext>();
    moves::<DcContext>();
    moves::<IncContext>();
    read_together::<AcSnapshot>();
    read_together::<DcSnapshot>();
    read_together::<IncSnapshot>();
};

impl Drop for IcecapsSnapshot {
    fn drop(&mut self) {
        // SAFETY: each pointer is NULL or a snapshot from its library, owned by this handle.
        unsafe {
            audiocaps::ac_snapshot_free(self.audio);
            displaycaps::dc_snapshot_free(self.display);
            inputcaps::inc_snapshot_free(self.input);
        }
    }
}

/// The ABI version of the loaded library ([`ICECAPS_ABI_VERSION`]).
#[unsafe(no_mangle)]
pub extern "C" fn icecaps_abi_version() -> u32 {
    ICECAPS_ABI_VERSION
}

/// IceCaps' version ([`VERSION`]), e.g. `"1.0.0"`, or `"1.0.0-preview.3.g2f6ab5d"` from a preview build (static string).
#[unsafe(no_mangle)]
pub extern "C" fn icecaps_version() -> *const c_char {
    static V: std::sync::OnceLock<CString> = std::sync::OnceLock::new();
    V.get_or_init(|| CString::new(VERSION).unwrap_or_default())
        .as_ptr()
}

/// The combined snapshot's schema id, `"icecaps-snapshot-v1"` (static string).
#[unsafe(no_mangle)]
pub extern "C" fn icecaps_schema_version() -> *const c_char {
    static V: std::sync::OnceLock<CString> = std::sync::OnceLock::new();
    V.get_or_init(|| CString::new(SCHEMA).unwrap_or_default())
        .as_ptr()
}

/// The last `icecaps_*` error on this thread (empty if none). Valid until the next failing call
/// on the thread. A library's failure reads `<library>: <its message>`.
#[unsafe(no_mangle)]
pub extern "C" fn icecaps_last_error() -> *const c_char {
    LAST_ERROR.with(|e| e.borrow().as_ptr())
}

/// Frees a string returned by an `icecaps_*` call. NULL is ignored.
///
/// # Safety
/// `s` must be NULL or a string returned by an `icecaps_*` call, freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn icecaps_string_free(s: *mut c_char) {
    if !s.is_null() {
        // SAFETY: `s` came from CString::into_raw in this crate.
        drop(unsafe { CString::from_raw(s) });
    }
}

fn boxed(ctx: IcecapsContext) -> *mut IcecapsContext {
    Box::into_raw(Box::new(ctx))
}

/// A context for the running system: one per library. NULL on error (any library failing).
#[unsafe(no_mangle)]
pub extern "C" fn icecaps_context_new() -> *mut IcecapsContext {
    let mut ctx = IcecapsContext {
        audio: std::ptr::null_mut(),
        display: std::ptr::null_mut(),
        input: std::ptr::null_mut(),
        generation: AtomicU64::new(0),
    };
    ctx.audio = audiocaps::ac_context_new();
    if ctx.audio.is_null() {
        // SAFETY: the library's static error string.
        set_error(format!("audiocaps: {}", unsafe {
            text(audiocaps::ac_last_error())
        }));
        return std::ptr::null_mut();
    }
    ctx.display = displaycaps::dc_context_new();
    if ctx.display.is_null() {
        // SAFETY: as above.
        set_error(format!("displaycaps: {}", unsafe {
            text(displaycaps::dc_last_error())
        }));
        return std::ptr::null_mut();
    }
    ctx.input = inputcaps::inc_context_new();
    if ctx.input.is_null() {
        // SAFETY: as above.
        set_error(format!("inputcaps: {}", unsafe {
            text(inputcaps::inc_last_error())
        }));
        return std::ptr::null_mut();
    }
    boxed(ctx)
}

/// A context that replays a combined fixture: `dir/audio`, `dir/display` and `dir/input`, each one
/// library's fixture. A missing subdirectory leaves that library out (its part is NULL); at least
/// one must exist. Never falls back to the live system. NULL on error.
///
/// # Safety
/// `dir` must be a valid NUL-terminated path.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn icecaps_context_new_fixture(dir: *const c_char) -> *mut IcecapsContext {
    // SAFETY: forwarded caller guarantee.
    let Some(d) = (unsafe { cstr(dir) }) else {
        set_error("dir is NULL or not UTF-8");
        return std::ptr::null_mut();
    };
    let sub = |name: &str| {
        let p = Path::new(d).join(name);
        p.is_dir()
            .then(|| CString::new(p.to_string_lossy().into_owned()).ok())
            .flatten()
    };
    let mut ctx = IcecapsContext {
        audio: std::ptr::null_mut(),
        display: std::ptr::null_mut(),
        input: std::ptr::null_mut(),
        generation: AtomicU64::new(0),
    };
    let (a, v, i) = (sub(PARTS[0]), sub(PARTS[1]), sub(PARTS[2]));
    if a.is_none() && v.is_none() && i.is_none() {
        set_error(format!("{d}: no audio, display or input fixture inside"));
        return std::ptr::null_mut();
    }
    if let Some(p) = a {
        // SAFETY: `p` is a valid C string.
        ctx.audio = unsafe { audiocaps::ac_context_new_fixture(p.as_ptr()) };
        if ctx.audio.is_null() {
            // SAFETY: the library's error string.
            set_error(format!("audiocaps: {}", unsafe {
                text(audiocaps::ac_last_error())
            }));
            return std::ptr::null_mut();
        }
    }
    if let Some(p) = v {
        // SAFETY: as above.
        ctx.display = unsafe { displaycaps::dc_context_new_fixture(p.as_ptr()) };
        if ctx.display.is_null() {
            // SAFETY: as above.
            set_error(format!("displaycaps: {}", unsafe {
                text(displaycaps::dc_last_error())
            }));
            return std::ptr::null_mut();
        }
    }
    if let Some(p) = i {
        // SAFETY: as above.
        ctx.input = unsafe { inputcaps::inc_context_new_fixture(p.as_ptr()) };
        if ctx.input.is_null() {
            // SAFETY: as above.
            set_error(format!("inputcaps: {}", unsafe {
                text(inputcaps::inc_last_error())
            }));
            return std::ptr::null_mut();
        }
    }
    boxed(ctx)
}

/// Frees a context. Snapshots taken from it stay valid. NULL is ignored.
///
/// # Safety
/// `ctx` must be NULL or a context from this library, freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn icecaps_context_free(ctx: *mut IcecapsContext) {
    if !ctx.is_null() {
        // SAFETY: from Box::into_raw in this crate.
        drop(unsafe { Box::from_raw(ctx) });
    }
}

/// One library's section as the C string it is passed on as (see [`sections`]).
type CSection = Option<Option<CString>>;

/// The sections as C strings.
fn c_sections(what: &str, sections: [Section; 3]) -> Result<[CSection; 3], String> {
    let mut out = [None, None, None];
    for ((o, s), part) in out.iter_mut().zip(sections).zip(PARTS) {
        *o = match s {
            None => None,
            Some(None) => Some(None),
            Some(Some(j)) => Some(Some(
                CString::new(j).map_err(|e| format!("{what}.{part}: {e}"))?,
            )),
        };
    }
    Ok(out)
}

fn ptr(s: &Option<CString>) -> *const c_char {
    s.as_ref().map_or(std::ptr::null(), |c| c.as_ptr())
}

/// The `libraries` object of the combined snapshot.
fn libraries_json() -> String {
    // SAFETY: the libraries' static strings.
    let schemas = unsafe {
        [
            text(audiocaps::ac_schema_version()),
            text(displaycaps::dc_schema_version()),
            text(inputcaps::inc_schema_version()),
        ]
    };
    let abis = [
        audiocaps::ac_abi_version(),
        displaycaps::dc_abi_version(),
        inputcaps::inc_abi_version(),
    ];
    // SAFETY: the libraries' static strings.
    let versions = unsafe {
        [
            text(audiocaps::ac_version()),
            text(displaycaps::dc_version()),
            text(inputcaps::inc_version()),
        ]
    };
    let mut m = serde_json::Map::new();
    for (i, (name, _)) in LIBRARIES.iter().enumerate() {
        m.insert(
            (*name).to_string(),
            serde_json::json!({ "version": versions[i], "abi": abis[i], "schema": schemas[i] }),
        );
    }
    Value::Object(m).to_string()
}

/// Probes every library in the context with its section of `scope_json` and `options_json`
/// (`{"audio": …, "display": …, "input": …}`; a missing or `null` section means that library's
/// default, `false` leaves it out; NULL means `{}`). Returns a combined snapshot to free with
/// [`icecaps_snapshot_free`], or NULL on error: in this version also when a single library fails.
///
/// # Safety
/// `ctx` must be a valid context that no other thread uses meanwhile; the strings NULL or valid NUL-terminated UTF-8.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn icecaps_probe(
    ctx: *mut IcecapsContext,
    scope_json: *const c_char,
    options_json: *const c_char,
) -> *mut IcecapsSnapshot {
    // SAFETY: caller passes a valid context or NULL.
    let Some(ctx) = (unsafe { ctx.as_ref() }) else {
        set_error("ctx is NULL");
        return std::ptr::null_mut();
    };
    // SAFETY: forwarded caller guarantee.
    let (scope, opts) = unsafe { (cstr(scope_json), cstr(options_json)) };
    if (!scope_json.is_null() && scope.is_none()) || (!options_json.is_null() && opts.is_none()) {
        set_error("scope or options is not UTF-8");
        return std::ptr::null_mut();
    }
    let (scope, mut opts) = match (
        sections::split("scope", scope),
        sections::split("options", opts),
    ) {
        (Ok(s), Ok(o)) => (s, o),
        (Err(e), _) | (_, Err(e)) => {
            set_error(e);
            return std::ptr::null_mut();
        }
    };
    // A library this probe leaves out, or the context lacks, doesn't count for CEC.
    let have = [
        !ctx.audio.is_null(),
        !ctx.display.is_null(),
        !ctx.input.is_null(),
    ];
    for ((o, s), h) in opts.iter_mut().zip(&scope).zip(have) {
        if s.is_none() || !h {
            *o = None;
        }
    }
    let cec = sections::keep_one_cec(&mut opts);
    let (scope, opts) = match (c_sections("scope", scope), c_sections("options", opts)) {
        (Ok(s), Ok(o)) => (s, o),
        (Err(e), _) | (_, Err(e)) => {
            set_error(e);
            return std::ptr::null_mut();
        }
    };
    let mut snap = IcecapsSnapshot {
        generation: 0,
        audio: std::ptr::null_mut(),
        display: std::ptr::null_mut(),
        input: std::ptr::null_mut(),
        json: String::new(),
        links: String::from("[]"),
        parts: [None, None, None],
    };
    let wanted = |i: usize| scope[i].is_some() && opts[i].is_some();
    // One after another (a seam: parallel probes are an internal change for later).
    if !ctx.audio.is_null() && wanted(0) {
        let (s, o) = (
            scope[0].as_ref().unwrap_or(&None),
            opts[0].as_ref().unwrap_or(&None),
        );
        // SAFETY: valid context and C strings.
        snap.audio = unsafe { audiocaps::ac_probe(ctx.audio, ptr(s), ptr(o)) };
        if snap.audio.is_null() {
            // SAFETY: the library's error string.
            set_error(format!("audiocaps: {}", unsafe {
                text(audiocaps::ac_last_error())
            }));
            return std::ptr::null_mut();
        }
    }
    if !ctx.display.is_null() && wanted(1) {
        let (s, o) = (
            scope[1].as_ref().unwrap_or(&None),
            opts[1].as_ref().unwrap_or(&None),
        );
        // SAFETY: as above.
        snap.display = unsafe { displaycaps::dc_probe(ctx.display, ptr(s), ptr(o)) };
        if snap.display.is_null() {
            // SAFETY: as above.
            set_error(format!("displaycaps: {}", unsafe {
                text(displaycaps::dc_last_error())
            }));
            return std::ptr::null_mut();
        }
    }
    if !ctx.input.is_null() && wanted(2) {
        let (s, o) = (
            scope[2].as_ref().unwrap_or(&None),
            opts[2].as_ref().unwrap_or(&None),
        );
        // SAFETY: as above.
        snap.input = unsafe { inputcaps::inc_probe(ctx.input, ptr(s), ptr(o)) };
        if snap.input.is_null() {
            // SAFETY: as above.
            set_error(format!("inputcaps: {}", unsafe {
                text(inputcaps::inc_last_error())
            }));
            return std::ptr::null_mut();
        }
    }
    // Every part succeeded: this probe counts (a failed probe leaves the bundle's generation).
    let generation = ctx.generation.fetch_add(1, Ordering::SeqCst) + 1;
    snap.generation = generation;
    // The parts are the libraries' own JSON, embedded byte for byte.
    // SAFETY: each snapshot is NULL or valid; each string is freed by its own library.
    let parts = unsafe {
        [
            if snap.audio.is_null() {
                None
            } else {
                take(
                    audiocaps::ac_snapshot_json(snap.audio),
                    audiocaps::ac_string_free,
                )
            },
            if snap.display.is_null() {
                None
            } else {
                take(
                    displaycaps::dc_snapshot_json(snap.display),
                    displaycaps::dc_string_free,
                )
            },
            if snap.input.is_null() {
                None
            } else {
                take(
                    inputcaps::inc_snapshot_json(snap.input),
                    inputcaps::inc_string_free,
                )
            },
        ]
    };
    // The cross-checks (P3): pure rules over the parts' JSON, the libraries' own output.
    let parsed: Vec<Option<Value>> = parts
        .iter()
        .map(|p| p.as_deref().and_then(|j| serde_json::from_str(j).ok()))
        .collect();
    let links = icecaps_rules::links(&icecaps_rules::Parts {
        audio: parsed[0].as_ref(),
        display: parsed[1].as_ref(),
        input: parsed[2].as_ref(),
    });
    snap.links = Value::Array(links).to_string();
    let part = |p: &Option<String>| p.as_deref().unwrap_or("null").to_string();
    snap.json = format!(
        "{{\"schema\":{},\"icecaps\":{},\"generation\":{generation},\"libraries\":{},\"cec\":{},\"audio\":{},\"display\":{},\"input\":{},\"links\":{}}}",
        Value::from(SCHEMA),
        Value::from(VERSION),
        libraries_json(),
        cec,
        part(&parts[0]),
        part(&parts[1]),
        part(&parts[2]),
        snap.links,
    );
    snap.parts = parts;
    Box::into_raw(Box::new(snap))
}

/// Frees a combined snapshot and the three snapshots it holds. NULL is ignored.
///
/// # Safety
/// `snap` must be NULL or a snapshot from [`icecaps_probe`], freed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn icecaps_snapshot_free(snap: *mut IcecapsSnapshot) {
    if !snap.is_null() {
        // SAFETY: from Box::into_raw in this crate.
        drop(unsafe { Box::from_raw(snap) });
    }
}

/// The bundle's generation: 1 for the context's first successful probe, then counting up (a failed
/// probe does not count). Each part keeps its own library's generation.
///
/// # Safety
/// `snap` must be NULL or a valid snapshot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn icecaps_snapshot_generation(snap: *const IcecapsSnapshot) -> u64 {
    // SAFETY: caller passes a valid snapshot or NULL.
    unsafe { snap.as_ref() }.map_or(0, |s| s.generation)
}

/// The AudioCaps snapshot, as AudioCaps made it (borrowed; valid until [`icecaps_snapshot_free`]),
/// or NULL when that part isn't there: AudioCaps was left out, or, in a later version, failed.
///
/// # Safety
/// `snap` must be NULL or a valid snapshot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn icecaps_audio(snap: *const IcecapsSnapshot) -> *const AcSnapshot {
    // SAFETY: caller passes a valid snapshot or NULL.
    unsafe { snap.as_ref() }.map_or(std::ptr::null(), |s| s.audio)
}

/// The DisplayCaps snapshot (borrowed), or NULL when that part isn't there (see [`icecaps_audio`]).
///
/// # Safety
/// `snap` must be NULL or a valid snapshot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn icecaps_display(snap: *const IcecapsSnapshot) -> *const DcSnapshot {
    // SAFETY: caller passes a valid snapshot or NULL.
    unsafe { snap.as_ref() }.map_or(std::ptr::null(), |s| s.display)
}

/// The InputCaps snapshot (borrowed), or NULL when that part isn't there (see [`icecaps_audio`]).
///
/// # Safety
/// `snap` must be NULL or a valid snapshot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn icecaps_input(snap: *const IcecapsSnapshot) -> *const IncSnapshot {
    // SAFETY: caller passes a valid snapshot or NULL.
    unsafe { snap.as_ref() }.map_or(std::ptr::null(), |s| s.input)
}

/// The links between the three libraries' views (owned JSON array): same device, audio-video
/// sync, audio follows the picture and the setup (`docs/design/P3-cross-checks.md`).
///
/// # Safety
/// `snap` must be a valid snapshot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn icecaps_links_json(snap: *const IcecapsSnapshot) -> *mut c_char {
    // SAFETY: caller passes a valid snapshot or NULL.
    match unsafe { snap.as_ref() } {
        Some(s) => owned(s.links.clone()),
        None => {
            set_error("snapshot is NULL");
            std::ptr::null_mut()
        }
    }
}

/// The combined snapshot as JSON (`icecaps-snapshot-v1`; owned). The parts are the libraries'
/// own JSON, byte for byte.
///
/// # Safety
/// `snap` must be a valid snapshot.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn icecaps_snapshot_json(snap: *const IcecapsSnapshot) -> *mut c_char {
    // SAFETY: caller passes a valid snapshot or NULL.
    match unsafe { snap.as_ref() } {
        Some(s) => owned(s.json.clone()),
        None => {
            set_error("snapshot is NULL");
            std::ptr::null_mut()
        }
    }
}

/// [`icecaps_can_play`]: yes.
pub const ICECAPS_YES: i32 = 1;
/// [`icecaps_can_play`]: no.
pub const ICECAPS_NO: i32 = 0;
/// [`icecaps_can_play`]: unknown, also when no display is linked to the audio endpoint.
pub const ICECAPS_UNKNOWN: i32 = -1;
/// [`icecaps_can_play`]: a bad argument (see [`icecaps_last_error`]).
pub const ICECAPS_ERROR: i32 = -2;

/// The display's part of [`icecaps_can_play`]'s reasons when DisplayCaps has no answer, in the
/// shape of DisplayCaps' own "unknown".
fn no_display_answer(missing: String) -> Value {
    serde_json::json!({ "path": null, "answer": "unknown", "missing": missing })
}

/// Can this film's picture and sound play here together? Asks AudioCaps (`ac_can_play` on
/// `audio_id`, `audio_path`, `audio_format_json`) and DisplayCaps (`dc_snapshot_can_show` on
/// `display_id`, `display_path`, `content_json`; NULL `display_id`: the display `same_device`
/// links to `audio_id`) and joins them: no if either says no, yes if both say yes, else unknown.
/// Without a linked display, or for a display without a usable presentation path (an unplugged
/// one), the picture's answer is unknown; only a wrong call is an error.
/// When `reasons_json` isn't NULL it receives an owned `{"audio": {"answer", "reason"},
/// "display": <DisplayCaps' answer>, "display_id": …}`, `display_id` null when none is linked.
/// Needs `effective` in both libraries' scope (the default). Returns [`ICECAPS_YES`],
/// [`ICECAPS_NO`], [`ICECAPS_UNKNOWN`] or [`ICECAPS_ERROR`].
///
/// # Safety
/// `snap` must be a valid snapshot; the strings NULL or valid NUL-terminated UTF-8;
/// `reasons_json` NULL or writable.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn icecaps_can_play(
    snap: *const IcecapsSnapshot,
    audio_id: *const c_char,
    display_id: *const c_char,
    audio_path: *const c_char,
    audio_format_json: *const c_char,
    display_path: *const c_char,
    content_json: *const c_char,
    reasons_json: *mut *mut c_char,
) -> i32 {
    if !reasons_json.is_null() {
        // SAFETY: caller guarantee (writable).
        unsafe { *reasons_json = std::ptr::null_mut() };
    }
    // SAFETY: caller passes a valid snapshot or NULL.
    let Some(s) = (unsafe { snap.as_ref() }) else {
        set_error("snapshot is NULL");
        return ICECAPS_ERROR;
    };
    if s.audio.is_null() || s.display.is_null() {
        set_error("can_play needs both the audio and the display part");
        return ICECAPS_ERROR;
    }
    // SAFETY: forwarded caller guarantee.
    let Some(aid) = (unsafe { cstr(audio_id) }) else {
        set_error("audio_id is NULL or not UTF-8");
        return ICECAPS_ERROR;
    };
    // AudioCaps answers "unknown" for an id it doesn't have; here that is a wrong call.
    // SAFETY: a valid snapshot; its ids are valid strings while it lives.
    let known = unsafe {
        (0..audiocaps::ac_snapshot_endpoint_count(s.audio))
            .any(|i| cstr(audiocaps::ac_snapshot_endpoint_id(s.audio, i)) == Some(aid))
    };
    if !known {
        set_error(format!("no audio endpoint {aid} in the snapshot"));
        return ICECAPS_ERROR;
    }
    // SAFETY: forwarded caller guarantee.
    let (path, content) = unsafe { (cstr(display_path), cstr(content_json)) };
    if content.is_none() || (path.is_none() && !display_path.is_null()) {
        set_error("content_json is NULL, or it or display_path is not UTF-8");
        return ICECAPS_ERROR;
    }
    // SAFETY: as above.
    let did = match unsafe { cstr(display_id) } {
        Some(d) => Some(d.to_string()),
        None if !display_id.is_null() => {
            set_error("display_id is not UTF-8");
            return ICECAPS_ERROR;
        }
        None => {
            let parsed: Vec<Option<Value>> = s
                .parts
                .iter()
                .map(|p| p.as_deref().and_then(|j| serde_json::from_str(j).ok()))
                .collect();
            let parts = icecaps_rules::Parts {
                audio: parsed[0].as_ref(),
                display: parsed[1].as_ref(),
                input: parsed[2].as_ref(),
            };
            icecaps_rules::linked_display(&parts, aid)
        }
    };
    let mut reason: *mut c_char = std::ptr::null_mut();
    // SAFETY: valid snapshot and C strings; `reason` is ours to free with AudioCaps' free.
    let a = unsafe {
        audiocaps::ac_can_play(
            s.audio,
            audio_id,
            audio_path,
            audio_format_json,
            &mut reason,
        )
    };
    // SAFETY: as above; AudioCaps' string, freed by AudioCaps.
    let a_reason = unsafe { take(reason, audiocaps::ac_string_free) };
    if a == audiocaps::AC_ERROR {
        // SAFETY: the library's error string.
        set_error(format!("audiocaps: {}", unsafe {
            text(audiocaps::ac_last_error())
        }));
        return ICECAPS_ERROR;
    }
    // SAFETY: valid snapshot and C strings; DisplayCaps' string, freed by DisplayCaps.
    let show = |id: *const c_char, path: *const c_char| unsafe {
        take(
            displaycaps::dc_snapshot_can_show(s.display, id, path, content_json),
            displaycaps::dc_string_free,
        )
    };
    // With a path named, DisplayCaps refuses only a wrong argument, and answers "unknown" for a
    // display that can't show anything now.
    let any_path = if display_path.is_null() {
        c"x11".as_ptr()
    } else {
        display_path
    };
    let d_val = match &did {
        Some(d) => {
            let Ok(d) = CString::new(d.as_str()) else {
                set_error("an id holds a NUL byte");
                return ICECAPS_ERROR;
            };
            match show(d.as_ptr(), display_path) {
                Some(j) => serde_json::from_str(&j).unwrap_or(Value::Null),
                None => {
                    // SAFETY: the library's error string.
                    let why = unsafe { text(displaycaps::dc_last_error()) };
                    // No path of its own to choose, as for an unplugged display: no wrong call.
                    if display_path.is_null() && show(d.as_ptr(), any_path).is_some() {
                        no_display_answer(why)
                    } else {
                        set_error(format!("displaycaps: {why}"));
                        return ICECAPS_ERROR;
                    }
                }
            }
        }
        None => {
            // No display to ask about. Any of them still tells whether the arguments are right.
            // SAFETY: a valid snapshot; NULL past the end.
            let any = unsafe { displaycaps::dc_snapshot_endpoint_id(s.display, 0) };
            if !any.is_null() && show(any, any_path).is_none() {
                // SAFETY: the library's error string.
                set_error(format!("displaycaps: {}", unsafe {
                    text(displaycaps::dc_last_error())
                }));
                return ICECAPS_ERROR;
            }
            no_display_answer(format!("no display is linked to {aid}; name one"))
        }
    };
    let d = match d_val.get("answer").and_then(Value::as_str) {
        Some("yes") => ICECAPS_YES,
        Some("no") => ICECAPS_NO,
        _ => ICECAPS_UNKNOWN,
    };
    let a = match a {
        x if x == audiocaps::AC_YES => ICECAPS_YES,
        x if x == audiocaps::AC_NO => ICECAPS_NO,
        _ => ICECAPS_UNKNOWN,
    };
    let answer = if a == ICECAPS_NO || d == ICECAPS_NO {
        ICECAPS_NO
    } else if a == ICECAPS_YES && d == ICECAPS_YES {
        ICECAPS_YES
    } else {
        ICECAPS_UNKNOWN
    };
    if !reasons_json.is_null() {
        let word = |x: i32| match x {
            ICECAPS_YES => "yes",
            ICECAPS_NO => "no",
            _ => "unknown",
        };
        let r = serde_json::json!({
            "audio": { "answer": word(a), "reason": a_reason },
            "display": d_val,
            "display_id": did,
        });
        // SAFETY: caller guarantee (writable); freed with icecaps_string_free.
        unsafe { *reasons_json = owned(r.to_string()) };
    }
    answer
}
