//! Quit, force quit, restart, pause and resume, with the refusals that keep them safe.
use crate::sample::ownership::{self, AppMeta, Resolver};
use crate::sample::Sampler;
use crate::sys::proc;
use objc2::rc::autoreleasepool;
use objc2_app_kit::NSRunningApplication;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Action {
    Quit,
    ForceQuit,
    Restart,
    Pause,
    Resume,
}

impl Action {
    pub fn parse(s: &str) -> Result<Action, String> {
        Ok(match s {
            "quit" => Action::Quit,
            "forceQuit" => Action::ForceQuit,
            "restart" => Action::Restart,
            "pause" => Action::Pause,
            "resume" => Action::Resume,
            _ => return Err("Unknown action.".into()),
        })
    }
}

/// Processes we have stopped, saved to disk so they are resumed even after a crash.
#[derive(Default)]
pub struct Paused {
    map: Mutex<HashMap<(i32, u64), String>>,
    file: Option<PathBuf>,
}

impl Paused {
    /// Resumes anything a previous run left stopped.
    pub fn open(dir: &std::path::Path) -> Paused {
        let file = dir.join("paused.json");
        let left: Vec<(i32, u64)> = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        for (pid, start) in left {
            if proc::start_ms(pid) == Some(start) {
                let _ = signal(pid, libc::SIGCONT);
            }
        }
        let _ = std::fs::remove_file(&file);
        Paused { map: Mutex::default(), file: Some(file) }
    }

    pub fn app_ids(&self) -> std::collections::HashSet<String> {
        self.map.lock().unwrap().values().cloned().collect()
    }

    fn save(&self, map: &HashMap<(i32, u64), String>) {
        if let Some(f) = &self.file {
            let keys: Vec<_> = map.keys().collect();
            let _ = std::fs::write(f, serde_json::to_vec(&keys).unwrap_or_default());
        }
    }

    fn add(&self, pid: i32, start: u64, app: &str) {
        let mut m = self.map.lock().unwrap();
        m.insert((pid, start), app.to_string());
        self.save(&m);
    }

    fn remove(&self, pid: i32, start: u64) {
        let mut m = self.map.lock().unwrap();
        m.remove(&(pid, start));
        self.save(&m);
    }

    pub fn resume_all(&self) {
        let mut m = self.map.lock().unwrap();
        for (pid, start) in m.keys() {
            if proc::start_ms(*pid) == Some(*start) {
                let _ = signal(*pid, libc::SIGCONT);
            }
        }
        m.clear();
        self.save(&m);
    }
}

fn signal(pid: i32, sig: i32) -> Result<(), String> {
    // pid 0 and negative pids address whole process groups
    if pid <= 1 {
        return Err("That process belongs to macOS.".into());
    }
    // SAFETY: plain signal to one positive pid.
    if unsafe { libc::kill(pid, sig) } == 0 {
        return Ok(());
    }
    match std::io::Error::last_os_error().raw_os_error() {
        Some(libc::ESRCH) => Ok(()), // already gone
        Some(libc::EPERM) => Err("You do not have permission to do that to this process.".into()),
        _ => Err("macOS would not send the signal.".into()),
    }
}

fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 only checks for existence.
    unsafe { libc::kill(pid, 0) == 0 }
}

fn refuse(pid: i32, meta: &AppMeta, name: &str) -> Result<(), String> {
    let own = std::process::id() as i32;
    if pid == own || (pid > 1 && proc::responsible(pid) == own) {
        return Err("Insideout will not do that to itself.".into());
    }
    if pid <= 1 || meta.kind == "system" || meta.protected || matches!(name, "Finder" | "Dock" | "WindowServer" | "loginwindow") {
        return Err(format!("{} is part of macOS and is left alone.", meta.name));
    }
    Ok(())
}

pub fn process_action(paused: &Paused, pid: i32, start: u64, action: Action) -> Result<(), String> {
    if pid <= 1 {
        return Err("That process belongs to macOS.".into());
    }
    let (mut buf, mut list) = (Vec::new(), Vec::new());
    proc::list(&mut buf, &mut list);
    let k = list.iter().find(|p| p.pid == pid && p.start_ms == start).ok_or("That process has already ended.")?;
    let id = ownership::identify(&mut Resolver::default(), k);
    refuse(pid, &id.meta, &id.name)?;
    match action {
        Action::Quit => {
            signal(pid, libc::SIGCONT)?;
            paused.remove(pid, start);
            signal(pid, libc::SIGTERM)
        }
        Action::ForceQuit => {
            paused.remove(pid, start);
            signal(pid, libc::SIGKILL)
        }
        Action::Pause => {
            paused.add(pid, start, &id.meta.id);
            signal(pid, libc::SIGSTOP)
        }
        Action::Resume => {
            paused.remove(pid, start);
            signal(pid, libc::SIGCONT)
        }
        Action::Restart => Err("Only apps can be restarted.".into()),
    }
}

/// The GUI application instances among `pids` that belong to this bundle.
fn running(pids: &[(i32, u64)], bundle: &str) -> Vec<(i32, objc2::rc::Retained<NSRunningApplication>)> {
    pids.iter()
        .filter_map(|&(pid, _)| {
            let app = NSRunningApplication::runningApplicationWithProcessIdentifier(pid)?;
            let path = app.bundleURL()?.path()?.to_string();
            (ownership::normalize(&path) == bundle).then_some((pid, app))
        })
        .collect()
}

/// `app_id` is an id from the snapshot. Blocks while restarting, so never call on the main thread.
pub fn app_action(paused: &Paused, app_id: &str, action: Action) -> Result<(), String> {
    if app_id == ownership::SYSTEM_ID {
        return Err("macOS itself cannot be quit or paused.".into());
    }
    let members: Vec<(proc::KProc, Arc<AppMeta>)> = Sampler::members().into_iter().filter(|(_, m)| m.id == app_id).collect();
    let Some(meta) = members.first().map(|m| m.1.clone()) else { return Err("That app is no longer running.".into()) };
    // check every member before signalling any
    for (p, m) in &members {
        refuse(p.pid, m, &p.comm_str())?;
    }
    let pids: Vec<(i32, u64)> = members.iter().map(|(p, _)| (p.pid, p.start_ms)).collect();
    let all = |sig: i32| -> Result<(), String> {
        let mut result = Ok(());
        for &(pid, start) in &pids {
            if proc::start_ms(pid) == Some(start) {
                result = result.and(signal(pid, sig));
            }
        }
        result
    };
    let resume = || {
        let r = all(libc::SIGCONT);
        for &(pid, start) in &pids {
            paused.remove(pid, start);
        }
        r
    };
    autoreleasepool(|_| match action {
        Action::Pause => {
            for &(pid, start) in &pids {
                paused.add(pid, start, app_id);
            }
            all(libc::SIGSTOP)
        }
        Action::Resume => resume(),
        Action::Quit => {
            // a stopped app cannot answer a quit request
            resume()?;
            let apps = meta.path.as_deref().map(|p| running(&pids, p)).unwrap_or_default();
            if apps.is_empty() {
                return all(libc::SIGTERM);
            }
            for (_, a) in apps {
                a.terminate();
            }
            Ok(())
        }
        Action::ForceQuit => {
            for (_, a) in meta.path.as_deref().map(|p| running(&pids, p)).unwrap_or_default() {
                a.forceTerminate();
            }
            let r = all(libc::SIGKILL);
            for &(pid, start) in &pids {
                paused.remove(pid, start);
            }
            r
        }
        Action::Restart => {
            let path = meta.path.clone().ok_or("Only apps can be restarted.")?;
            resume()?;
            let apps = running(&pids, &path);
            if apps.is_empty() {
                return Err(format!("{} has no window to restart.", meta.name));
            }
            for (_, a) in &apps {
                a.terminate();
            }
            let deadline = Instant::now() + Duration::from_secs(15);
            while apps.iter().any(|(pid, _)| alive(*pid)) {
                if Instant::now() > deadline {
                    return Err(format!("{} did not quit, so it was not reopened. It may be asking you to save.", meta.name));
                }
                std::thread::sleep(Duration::from_millis(200));
            }
            std::process::Command::new("/usr/bin/open").arg(&path).status().ok().filter(|s| s.success()).map(drop).ok_or_else(|| format!("Could not reopen {}.", meta.name))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stat(pid: i32) -> Option<u8> {
        let (mut buf, mut list) = (Vec::new(), Vec::new());
        proc::list(&mut buf, &mut list);
        list.iter().find(|p| p.pid == pid).map(|p| p.stat)
    }

    /// Signals are only ever sent to a `sleep` started here.
    #[test]
    fn pause_resume_quit_a_throwaway_process() {
        let mut child = std::process::Command::new("/bin/sleep").arg("30").spawn().unwrap();
        let pid = child.id() as i32;
        let start = proc::start_ms(pid).unwrap();
        let paused = Paused::default();
        // a child of this process counts as "ourselves" only if macOS says we are responsible
        if proc::responsible(pid) == std::process::id() as i32 {
            assert!(process_action(&paused, pid, start, Action::Pause).is_err());
            child.kill().unwrap();
            child.wait().unwrap();
            return;
        }
        let meta = ownership::identify(&mut Resolver::default(), &{
            let (mut buf, mut list) = (Vec::new(), Vec::new());
            proc::list(&mut buf, &mut list);
            *list.iter().find(|p| p.pid == pid).unwrap()
        });
        if meta.meta.kind == "system" {
            // run from a context where /bin/sleep counts as macOS: it must be refused
            assert!(process_action(&paused, pid, start, Action::Pause).is_err());
        } else {
            eprintln!("exercising pause, resume and quit on sleep {pid}, owned by {}", meta.meta.name);
            assert!(process_action(&paused, pid, start + 1, Action::Pause).is_err(), "wrong start time");
            process_action(&paused, pid, start, Action::Pause).unwrap();
            std::thread::sleep(Duration::from_millis(100));
            assert_eq!(stat(pid), Some(proc::SSTOP));
            process_action(&paused, pid, start, Action::Resume).unwrap();
            std::thread::sleep(Duration::from_millis(100));
            assert_ne!(stat(pid), Some(proc::SSTOP));
            process_action(&paused, pid, start, Action::Quit).unwrap();
            assert!(!child.wait().unwrap().success());
            return;
        }
        child.kill().unwrap();
        child.wait().unwrap();
    }

    #[test]
    fn refusals() {
        let paused = Paused::default();
        assert!(app_action(&paused, "system", Action::ForceQuit).is_err());
        assert!(process_action(&paused, 1, 0, Action::ForceQuit).is_err());
        assert!(process_action(&paused, 0, 0, Action::ForceQuit).is_err());
        let own = std::process::id() as i32;
        assert!(process_action(&paused, own, proc::start_ms(own).unwrap(), Action::Pause).is_err());
    }
}
