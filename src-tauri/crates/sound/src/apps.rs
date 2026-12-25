//! Groups Core Audio process objects by the app responsible for them.

use crate::hal;
use objc2_core_audio::*;
use std::collections::HashMap;
use std::ffi::c_void;

extern "C" {
    // In libSystem.
    fn responsibility_get_pid_responsible_for_pid(pid: libc::pid_t) -> libc::pid_t;
}

#[derive(Debug, Clone)]
pub(crate) struct Group {
    pub name: String,
    pub path: Option<String>,
    /// Core Audio process objects, sorted.
    pub objects: Vec<u32>,
    pub playing: bool,
}

fn exe_path(pid: libc::pid_t) -> Option<String> {
    let mut buf = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: the buffer and its length match.
    let n = unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr().cast::<c_void>(), buf.len() as u32) };
    (n > 0).then(|| String::from_utf8_lossy(&buf[..n as usize]).into_owned())
}

/// The outermost `.app` bundle containing `path`.
pub(crate) fn outermost_app(path: &str) -> Option<&str> {
    let end = path.find(".app/").map(|i| i + 4)?;
    Some(&path[..end])
}

fn is_system(path: &str) -> bool {
    path.starts_with("/System/Library/")
        || path.starts_with("/usr/libexec/")
        || path.starts_with("/usr/sbin/")
        || path.starts_with("/Library/Apple/")
        || path.starts_with("/Library/Audio/")
}

/// (id, name, bundle path) for an executable, or None for system daemons.
pub(crate) fn identify(exe: &str) -> Option<(String, String, Option<String>)> {
    if let Some(app) = outermost_app(exe) {
        if is_system(app) {
            return None;
        }
        let name = app.rsplit('/').next().unwrap_or(app).trim_end_matches(".app");
        return Some((app.to_string(), name.to_string(), Some(app.to_string())));
    }
    if is_system(exe) || exe.starts_with("/System/") {
        return None;
    }
    let name = exe.rsplit('/').next().filter(|n| !n.is_empty())?;
    Some((format!("tool:{name}"), name.to_string(), None))
}

/// All audio process objects, grouped by app id. With `only`, every other pid is ignored.
pub(crate) fn scan(only: Option<libc::pid_t>) -> HashMap<String, Group> {
    let me = std::process::id() as libc::pid_t;
    let my_app = exe_path(me).and_then(|p| outermost_app(&p).map(str::to_string));
    let mut groups: HashMap<String, Group> = HashMap::new();

    for object in hal::object_list(hal::SYSTEM, kAudioHardwarePropertyProcessObjectList, hal::GLOBAL) {
        // SAFETY: the PID property is a pid_t, IsRunningOutput a UInt32.
        let Some(pid) =
            (unsafe { hal::get::<libc::pid_t>(object, kAudioProcessPropertyPID, hal::GLOBAL, 0) })
        else {
            continue;
        };
        if pid <= 0 || pid == me || only.is_some_and(|p| p != pid) {
            continue;
        }
        // SAFETY: takes and returns a pid.
        let responsible = unsafe { responsibility_get_pid_responsible_for_pid(pid) };
        let responsible = if responsible > 0 { responsible } else { pid };
        // Our own helpers (web views).
        if only.is_none() && responsible == me {
            continue;
        }
        let Some(exe) = exe_path(responsible).or_else(|| exe_path(pid)) else {
            continue;
        };
        // A real app can be launched by a system process, so fall back to the process itself.
        // A restricted engine always names the process, not whatever launched it.
        let own = || exe_path(pid).as_deref().and_then(identify);
        let found = if only.is_some() {
            own()
        } else {
            identify(&exe).or_else(own)
        };
        if let Some(found) = found {
            push(&mut groups, found, object, &my_app, only);
        }
    }
    for g in groups.values_mut() {
        g.objects.sort_unstable();
    }
    groups
}

fn push(
    groups: &mut HashMap<String, Group>,
    (id, name, path): (String, String, Option<String>),
    object: u32,
    my_app: &Option<String>,
    only: Option<libc::pid_t>,
) {
    if only.is_none() && my_app.as_deref() == Some(id.as_str()) {
        return;
    }
    // SAFETY: IsRunningOutput is a UInt32.
    let playing = unsafe { hal::get::<u32>(object, kAudioProcessPropertyIsRunningOutput, hal::GLOBAL, 0) }
        .is_some_and(|v| v != 0);
    let group = groups.entry(id).or_insert(Group {
        name,
        path,
        objects: Vec::new(),
        playing: false,
    });
    group.objects.push(object);
    group.playing |= playing;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifies_apps_tools_and_daemons() {
        let (id, name, _) = identify(
            "/Applications/Google Chrome.app/Contents/Frameworks/X.framework/Helpers/Google Chrome Helper.app/Contents/MacOS/h",
        )
        .unwrap();
        assert_eq!(
            (id.as_str(), name.as_str()),
            ("/Applications/Google Chrome.app", "Google Chrome")
        );
        assert_eq!(identify("/usr/bin/afplay").unwrap().0, "tool:afplay");
        assert_eq!(
            identify("/System/Applications/Music.app/Contents/MacOS/Music")
                .unwrap()
                .1,
            "Music"
        );
        assert!(identify("/usr/sbin/systemsoundserverd").is_none());
        assert!(
            identify("/System/Library/CoreServices/ControlCenter.app/Contents/MacOS/ControlCenter").is_none()
        );
    }
}
