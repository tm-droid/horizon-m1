//! Compat state: mod id, collected settings, event listeners, and the scoped current host.
use crate::jrt::enums::values;
use crate::jrt::string::display;
use crate::jrt::*;
use mod_api::*;
use std::cell::Cell;
use std::sync::Mutex;

#[derive(Clone)]
pub enum Kind {
    Bool(bool),
    Enum { class: &'static Class, default: i32 },
    Str(String),
}
#[derive(Clone)]
pub struct Def {
    pub key: String,
    pub kind: Kind,
}
impl Def {
    pub fn label(&self, mod_id: &str) -> String {
        format!("{mod_id}.config.{}", self.key)
    }
    pub fn constants(&self) -> Vec<String> {
        match &self.kind {
            Kind::Enum { class, .. } => values(class)
                .iter()
                .map(|v| v.as_ref().and_then(|o| o.enum_base()).and_then(|b| display(&b.name).ok()).unwrap_or_default().to_lowercase())
                .collect(),
            _ => vec![],
        }
    }
    pub fn options(&self, mod_id: &str) -> Vec<String> {
        let l = self.label(mod_id);
        self.constants().into_iter().map(|c| format!("{l}.{c}")).collect()
    }
}

static MOD_ID: Mutex<&'static str> = Mutex::new("");
static SETTINGS: Mutex<Vec<Def>> = Mutex::new(Vec::new());
static LISTENERS: Mutex<Vec<Ref>> = Mutex::new(Vec::new());
static PATH: Mutex<Vec<String>> = Mutex::new(Vec::new());

pub fn reset() {
    lk(&SETTINGS).clear();
    lk(&LISTENERS).clear();
    lk(&PATH).clear();
}
pub fn mod_id() -> &'static str {
    *lk(&MOD_ID)
}
pub fn settings() -> Vec<Def> {
    lk(&SETTINGS).clone()
}
pub fn add_setting(d: Def) {
    lk(&SETTINGS).push(d);
}
pub fn listeners() -> Vec<Ref> {
    lk(&LISTENERS).clone()
}
pub fn add_listener(l: Ref) {
    lk(&LISTENERS).push(l);
}
pub fn push_path(s: &str) {
    lk(&PATH).push(s.to_string());
}
pub fn pop_path() {
    lk(&PATH).pop();
}
pub fn key_for(name: &str) -> String {
    let mut parts = lk(&PATH).clone();
    parts.push(name.to_string());
    parts
        .join(".")
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_lowercase() || c.is_ascii_digit() || "_.-".contains(c) { c } else { '_' })
        .collect()
}

pub fn register(
    registrar: &mut dyn Registrar,
    _ctx: &RegistrationContext,
    mod_id: &'static str,
    entrypoints: fn() -> Result<(), Throw>,
) {
    reset();
    *lk(&MOD_ID) = mod_id;
    if let Err(t) = entrypoints() {
        eprintln!("[compat] {mod_id}: entrypoint threw {t:?}");
    }
    for d in settings() {
        let label = d.label(mod_id);
        let spec = match &d.kind {
            Kind::Bool(b) => SettingSpec::toggle(d.key.clone(), label, *b),
            Kind::Enum { default, .. } => SettingSpec::choice(d.key.clone(), label, d.options(mod_id), *default as usize),
            Kind::Str(_) => continue,
        };
        if registrar.register_setting(spec).is_err() {
            eprintln!("[compat] {mod_id}: could not register setting {}", d.key);
        }
    }
}

type HostPtr = *const (dyn ClientHost + 'static);
thread_local! {
    static HOST: Cell<Option<HostPtr>> = const { Cell::new(None) };
}

/// Restores the previous host when dropped, also while unwinding.
pub struct HostGuard(Option<HostPtr>);
impl Drop for HostGuard {
    fn drop(&mut self) {
        HOST.with(|c| c.set(self.0));
    }
}

/// Makes `host` the current host of this thread until the guard drops.
///
/// Safety: the pointer's lifetime is erased, but it is only read by `with_host` on this thread while the
/// guard is alive, and the guard borrows nothing yet is dropped before `host`'s borrow ends in every caller
/// (it is a local of the hook function that received `host`). Drop also runs on unwind, so no dangling
/// pointer survives a panic.
pub fn enter(host: &dyn ClientHost) -> HostGuard {
    let p: *const (dyn ClientHost + '_) = host;
    let p: HostPtr = unsafe { std::mem::transmute(p) };
    HostGuard(HOST.with(|c| c.replace(Some(p))))
}

pub fn with_host<R>(f: impl FnOnce(Option<&dyn ClientHost>) -> R) -> R {
    let p = HOST.with(|c| c.get());
    // SAFETY: see `enter`; the guard that set `p` is still alive on this thread.
    f(p.map(|p| unsafe { &*p }))
}
