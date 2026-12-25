//! Decides which app each process belongs to.
use crate::sys::{self, proc};
use core_foundation::base::{CFType, TCFType};
use core_foundation::data::CFData;
use core_foundation::propertylist;
use core_foundation::string::CFString;
use std::collections::HashMap;
use std::sync::Arc;

pub const SYSTEM_ID: &str = "system";
pub const SYSTEM_NAME: &str = "macOS";

#[derive(Debug, PartialEq)]
pub struct AppMeta {
    pub id: String,
    pub name: String,
    pub path: Option<String>,
    pub kind: &'static str,
    /// Finder, Dock and friends may be shown but never signalled.
    pub protected: bool,
}

pub struct Resolver {
    metas: HashMap<String, Arc<AppMeta>>,
    system: Arc<AppMeta>,
}

/// Cryptex mounts are an implementation detail; report the path users see.
pub fn normalize(path: &str) -> String {
    for p in ["/System/Volumes/Preboot/Cryptexes/App", "/System/Cryptexes/App"] {
        if let Some(rest) = path.strip_prefix(p) {
            if rest.starts_with("/System/Applications/Safari.app") {
                return rest.replacen("/System/Applications", "/Applications", 1);
            }
            return rest.to_string();
        }
    }
    path.to_string()
}

/// The outermost `.app` directory containing the executable.
pub fn outer_bundle(path: &str) -> Option<&str> {
    let i = path.find(".app/")?;
    Some(&path[..i + 4])
}

/// Parts of macOS itself, as opposed to apps a person opens.
pub fn is_system_path(path: &str) -> bool {
    if path.starts_with("/System/Applications/") || path.starts_with("/System/Library/CoreServices/Finder.app") {
        return false;
    }
    ["/System/", "/usr/libexec/", "/usr/sbin/", "/usr/bin/", "/sbin/", "/bin/", "/Library/Apple/", "/Library/SystemExtensions/", "/Library/PrivilegedHelperTools/com.apple."]
        .iter()
        .any(|p| path.starts_with(p))
}

/// A readable tool name: skips version-number file names like `.../claude/versions/2.1.3`.
pub fn tool_name(path: &str) -> String {
    let versionish = |s: &str| s.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '_')) && s.chars().any(|c| c.is_ascii_digit());
    path.rsplit('/')
        .find(|s| !s.is_empty() && !versionish(s) && !matches!(*s, "versions" | "bin"))
        .unwrap_or(path)
        .to_string()
}

fn bundle_name(bundle: &str) -> String {
    let stem = bundle.rsplit('/').next().unwrap_or(bundle).trim_end_matches(".app").to_string();
    let Ok(bytes) = std::fs::read(format!("{bundle}/Contents/Info.plist")) else { return stem };
    let Ok((raw, _)) = propertylist::create_with_data(CFData::from_buffer(&bytes), 0) else { return stem };
    // SAFETY: create rule; wrapped once so it is released once.
    let plist = unsafe { CFType::wrap_under_create_rule(raw) };
    let Some(dict) = sys::iokit::as_dict(&plist) else { return stem };
    for key in ["CFBundleDisplayName", "CFBundleName"] {
        if let Some(s) = sys::iokit::dict_get(&dict, key).and_then(|v| v.downcast::<CFString>()) {
            let s = s.to_string();
            if !s.trim().is_empty() {
                return s;
            }
        }
    }
    stem
}

impl Default for Resolver {
    fn default() -> Self {
        let system = Arc::new(AppMeta { id: SYSTEM_ID.into(), name: SYSTEM_NAME.into(), path: None, kind: "system", protected: true });
        Resolver { metas: HashMap::new(), system }
    }
}

impl Resolver {
    fn app(&mut self, bundle: &str) -> Arc<AppMeta> {
        self.metas
            .entry(bundle.to_string())
            .or_insert_with(|| {
                let protected = ["/Finder.app", "/Dock.app", "/loginwindow.app", "/Insideout.app"].iter().any(|s| bundle.ends_with(s));
                Arc::new(AppMeta { id: bundle.into(), name: bundle_name(bundle), path: Some(bundle.into()), kind: "app", protected })
            })
            .clone()
    }

    fn tool(&mut self, name: String) -> Arc<AppMeta> {
        let id = format!("tool:{name}");
        self.metas
            .entry(id.clone())
            .or_insert_with(|| {
                let protected = matches!(name.as_str(), "WindowServer" | "loginwindow" | "insideout");
                Arc::new(AppMeta { id, name, path: None, kind: "tool", protected })
            })
            .clone()
    }

    /// `path` is the process's own executable; `responsible` that of the responsible process if different.
    pub fn resolve(&mut self, path: Option<&str>, responsible: Option<&str>) -> Arc<AppMeta> {
        let own = path.map(normalize);
        let resp = responsible.map(normalize);
        let own_app = own.as_deref().and_then(outer_bundle).filter(|b| !is_system_path(b));
        let resp_app = resp.as_deref().and_then(outer_bundle).filter(|b| !is_system_path(b));
        if let Some(b) = resp_app.or(own_app) {
            return self.app(b);
        }
        match resp.as_deref().or(own.as_deref()) {
            Some(p) if !is_system_path(p) => self.tool(tool_name(p)),
            _ => self.system.clone(),
        }
    }
}

#[derive(Debug)]
pub struct Identity {
    pub name: String,
    pub path: Option<String>,
    pub meta: Arc<AppMeta>,
}

/// Looks up everything about a process that does not change while it lives.
pub fn identify(resolver: &mut Resolver, p: &proc::KProc) -> Identity {
    let path = if p.pid == 0 { None } else { proc::path(p.pid) };
    let r = if p.pid > 1 { proc::responsible(p.pid) } else { p.pid };
    let resp_path = if r != p.pid && r > 1 { proc::path(r) } else { None };
    let meta = resolver.resolve(path.as_deref(), resp_path.as_deref());
    let name = proc::name(p.pid).filter(|s| !s.is_empty()).unwrap_or_else(|| {
        // p_comm is cut at 16 characters; the path has the full name
        match path.as_deref().map(|s| s.rsplit('/').next().unwrap_or(s)) {
            Some(f) if f.starts_with(&p.comm_str()) => f.to_string(),
            _ if p.pid == 0 => "kernel_task".into(),
            _ => p.comm_str(),
        }
    });
    Identity { name, path, meta }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ownership_rules() {
        let mut r = Resolver::default();
        let helper = "/Applications/Foo.app/Contents/Frameworks/Foo Helper (Renderer).app/Contents/MacOS/Foo Helper";
        assert_eq!(r.resolve(Some(helper), None).id, "/Applications/Foo.app");
        // a CLI tool counts toward the app that ran it
        let term = "/System/Applications/Utilities/Terminal.app/Contents/MacOS/Terminal";
        assert_eq!(r.resolve(Some("/opt/homebrew/bin/node"), Some(term)).id, "/System/Applications/Utilities/Terminal.app");
        assert_eq!(r.resolve(Some("/opt/homebrew/bin/node"), None).id, "tool:node");
        assert_eq!(r.resolve(Some("/usr/libexec/trustd"), None).id, "system");
        assert_eq!(r.resolve(Some("/System/Library/CoreServices/Dock.app/Contents/MacOS/Dock"), None).id, "system");
        assert!(r.resolve(Some("/System/Library/CoreServices/Finder.app/Contents/MacOS/Finder"), None).protected);
        // WebKit XPC service goes to the app responsible for it
        let xpc = "/System/Library/Frameworks/WebKit.framework/Versions/A/XPCServices/com.apple.WebKit.WebContent.xpc/Contents/MacOS/com.apple.WebKit.WebContent";
        let safari = "/System/Volumes/Preboot/Cryptexes/App/System/Applications/Safari.app/Contents/MacOS/Safari";
        assert_eq!(r.resolve(Some(xpc), Some(safari)).id, "/Applications/Safari.app");
        assert_eq!(tool_name("/Users/x/.local/share/claude/versions/2.1.3"), "claude");
    }
}
