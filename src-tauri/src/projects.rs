//! Dev servers: processes of yours listening on a TCP port, grouped by project folder.
use crate::sample::Sample;
use crate::sys::{self, proc};
use crate::types::{DevServer, Project};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const MARKERS: [&str; 10] = ["package.json", "pyproject.toml", "Cargo.toml", "go.mod", "Gemfile", "requirements.txt", "composer.json", "pom.xml", "build.gradle", "deno.json"];

fn runtime(path: &str, argv: &[String]) -> Option<&'static str> {
    let file = path.rsplit('/').next().unwrap_or("").to_ascii_lowercase();
    // interpreters ship small .app bundles of their own; other bundled helpers belong to apps
    if path.contains(".app/") && !path.contains("/Python.app/") {
        return None;
    }
    let script = argv.iter().take(4).map(|a| a.to_ascii_lowercase()).collect::<Vec<_>>().join(" ");
    let uses = |name: &str| script.contains(&format!("/{name}")) || script.split_whitespace().any(|w| w == name);
    Some(match file.as_str() {
        "node" if script.starts_with("next-server") || uses("next") => "next",
        "node" if uses("vite") || uses("vite.js") => "vite",
        "node" => "node",
        "bun" => "bun",
        "deno" => "deno",
        "ruby" => "ruby",
        "java" => "java",
        f if f.starts_with("python") => "python",
        f if f.starts_with("php") => "php",
        f if f.starts_with("ruby") => "ruby",
        _ if path.contains("/target/debug/") || path.contains("/target/release/") => "rust",
        _ if path.contains("/go-build") || path.contains("/go/bin/") => "go",
        _ => return None,
    })
}

/// The nearest ancestor of `cwd` that looks like a project, else `cwd` itself.
fn project_root(cwd: &Path, home: &Path) -> PathBuf {
    let mut dir = cwd;
    loop {
        if dir == home {
            break;
        }
        if dir.join(".git").exists() || MARKERS.iter().any(|m| dir.join(m).exists()) {
            return dir.to_path_buf();
        }
        match dir.parent() {
            Some(p) if p != Path::new("/") => dir = p,
            _ => break,
        }
    }
    cwd.to_path_buf()
}

fn command_line(argv: &[String], fallback: &str) -> String {
    let short: Vec<&str> = argv.iter().map(|a| if a.starts_with('/') { a.rsplit('/').next().unwrap_or(a) } else { a.as_str() }).filter(|a| !a.is_empty()).collect();
    let mut s = if short.is_empty() { fallback.to_string() } else { short.join(" ") };
    if let Some((i, _)) = s.char_indices().nth(120) {
        s.truncate(i);
        s.push('…');
    }
    s
}

pub fn list(sample: &Sample) -> Vec<Project> {
    let home = sys::home_dir();
    let own = std::process::id() as i32;
    let ncpu = sample.snapshot.cpu.cores.len().max(1) as f64;
    let now = sys::now_ms();
    let mut projects: BTreeMap<PathBuf, Vec<DevServer>> = BTreeMap::new();
    for p in sample.procs.iter().filter(|p| !p.limited && p.pid != own && p.ident.meta.kind != "system") {
        let Some(path) = p.ident.path.as_deref() else { continue };
        // cheap rejection before asking for arguments
        if runtime(path, &[]).is_none() {
            continue;
        }
        let ports = proc::listening_ports(p.pid);
        if ports.is_empty() {
            continue;
        }
        let Some(cwd) = proc::cwd(p.pid).filter(|c| c != "/") else { continue };
        let argv = proc::args(p.pid);
        let Some(rt) = runtime(path, &argv) else { continue };
        projects.entry(project_root(Path::new(&cwd), &home)).or_default().push(DevServer {
            pid: p.pid,
            start_time: p.start_ms,
            runtime: rt.into(),
            command: command_line(&argv, &p.ident.name),
            ports,
            cpu: p.cpu,
            memory: p.memory,
            uptime_sec: now.saturating_sub(p.start_ms) / 1000,
            idle: p.cpu_avg_core < 0.5 && p.cpu * ncpu < 5.0,
        });
    }
    let mut out: Vec<Project> = projects
        .into_iter()
        .map(|(path, mut servers)| {
            servers.sort_by_key(|s| s.ports.first().copied());
            let shown = path.to_string_lossy().into_owned();
            Project {
                id: shown.clone(),
                name: path.file_name().map_or_else(|| shown.clone(), |n| n.to_string_lossy().into_owned()),
                path: shown,
                memory: servers.iter().map(|s| s.memory).sum(),
                cpu: servers.iter().map(|s| s.cpu).sum(),
                idle: servers.iter().all(|s| s.idle),
                servers,
            }
        })
        .collect();
    out.sort_by_key(|p| std::cmp::Reverse(p.memory));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtimes() {
        let a = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(runtime("/opt/homebrew/bin/node", &a("node /x/node_modules/.bin/vite --port 1")), Some("vite"));
        assert_eq!(runtime("/opt/homebrew/bin/node", &a("next-server (v15)")), Some("next"));
        assert_eq!(runtime("/opt/homebrew/bin/node", &a("node server.js")), Some("node"));
        assert_eq!(runtime("/Applications/X.app/Contents/Resources/node", &[]), None);
        assert_eq!(runtime("/opt/homebrew/Frameworks/Python.framework/Versions/3.13/Resources/Python.app/Contents/MacOS/Python", &[]), Some("python"));
        assert_eq!(runtime("/Users/x/api/target/debug/api", &[]), Some("rust"));
        assert_eq!(runtime("/usr/local/bin/postgres", &[]), None);
    }
}
