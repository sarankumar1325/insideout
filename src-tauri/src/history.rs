//! 30 days of history in SQLite. Samples are summed in memory into three bucket sizes
//! and written at most once a minute; each row keeps sums and a count so it can be merged.
use crate::sample::Sample;
use crate::types::{Alert, History, HistoryApp, HistoryPoint};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

const HOUR: u64 = 3_600_000;
/// (bucket length, how long rows are kept)
const TIERS: [(u64, u64); 3] = [(10_000, 24 * HOUR), (60_000, 48 * HOUR), (600_000, 30 * 24 * HOUR)];
const FLUSH_MS: u64 = 60_000;
const TOP_APPS: usize = 15;

// columns of `samples` after (tier, t), in order
const COLS: [&str; 18] = ["n", "cpu_user", "cpu_sys", "mem_used", "mem_comp", "disk_r", "disk_w", "net_d", "net_u", "gpu", "watts", "watts_n", "batt", "batt_n", "temp_c", "temp_c_n", "temp_g", "temp_g_n"];
type Sums = [f64; 18];
const APP_COLS: [&str; 6] = ["cpu", "mem", "disk", "net", "gpu", "watts"];
type AppSums = [f64; 6];

#[derive(Default)]
struct Bucket {
    sums: Sums,
    apps: HashMap<String, AppSums>,
}

pub struct Store {
    db: Connection,
    path: PathBuf,
    pending: BTreeMap<(usize, u64), Bucket>,
    names: HashMap<String, (String, Option<String>)>,
    flushed_at: u64,
    pruned_at: u64,
}

fn sql(e: rusqlite::Error) -> String {
    format!("The history database failed: {e}.")
}

fn schema(db: &Connection) -> rusqlite::Result<()> {
    let cols = COLS.map(|c| format!("{c} REAL NOT NULL")).join(",");
    let app_cols = APP_COLS.map(|c| format!("{c} REAL NOT NULL")).join(",");
    db.execute_batch(&format!(
        "CREATE TABLE IF NOT EXISTS samples(tier INTEGER, t INTEGER, {cols}, PRIMARY KEY(tier,t)) WITHOUT ROWID;
         CREATE TABLE IF NOT EXISTS apps(id INTEGER PRIMARY KEY, key TEXT UNIQUE NOT NULL, name TEXT NOT NULL, path TEXT);
         CREATE TABLE IF NOT EXISTS app_samples(tier INTEGER, t INTEGER, app INTEGER, {app_cols}, PRIMARY KEY(tier,t,app)) WITHOUT ROWID;
         CREATE TABLE IF NOT EXISTS kv(key TEXT PRIMARY KEY, value TEXT NOT NULL);
         CREATE TABLE IF NOT EXISTS alerts(id INTEGER PRIMARY KEY AUTOINCREMENT, ts INTEGER, rule TEXT, app_id TEXT, app_name TEXT, app_path TEXT, message TEXT);"
    ))
}

impl Store {
    pub fn open(dir: &Path) -> Result<Store, String> {
        std::fs::create_dir_all(dir).map_err(|e| format!("Could not create the data folder: {e}."))?;
        let path = dir.join("history.sqlite");
        let db = Connection::open(&path).map_err(sql)?;
        db.pragma_update(None, "journal_mode", "WAL").map_err(sql)?;
        db.pragma_update(None, "synchronous", "NORMAL").map_err(sql)?;
        db.pragma_update(None, "journal_size_limit", 4 * 1024 * 1024).map_err(sql)?;
        schema(&db).map_err(sql)?;
        Ok(Store { db, path, pending: BTreeMap::new(), names: HashMap::new(), flushed_at: 0, pruned_at: 0 })
    }

    pub fn record(&mut self, s: &Sample) {
        let snap = &s.snapshot;
        let e = &snap.energy;
        let batt = e.battery.as_ref().map(|b| b.percent);
        let opt = |v: Option<f64>| (v.unwrap_or(0.0), v.is_some() as u8 as f64);
        let (w, wn) = opt(e.system_watts);
        let (b, bn) = opt(batt);
        let (tc, tcn) = opt(snap.thermal.cpu);
        let (tg, tgn) = opt(snap.thermal.gpu);
        let row: Sums = [
            1.0, snap.cpu.user, snap.cpu.system, snap.memory.used as f64, snap.memory.compressed as f64,
            snap.disk.read_bps, snap.disk.write_bps, snap.network.down_bps, snap.network.up_bps, snap.gpu.usage,
            w, wn, b, bn, tc, tcn, tg, tgn,
        ];
        for a in &snap.apps {
            if !self.names.contains_key(&a.id) {
                self.names.insert(a.id.clone(), (a.name.clone(), a.path.clone()));
            }
        }
        for (tier, (len, _)) in TIERS.iter().enumerate() {
            let bucket = self.pending.entry((tier, snap.ts / len * len)).or_default();
            for (acc, v) in bucket.sums.iter_mut().zip(row) {
                *acc += v;
            }
            for a in &snap.apps {
                let acc = bucket.apps.entry(a.id.clone()).or_default();
                let vals = [a.cpu, a.memory as f64, a.disk_read + a.disk_write, a.net_down + a.net_up, a.gpu, a.watts];
                for (x, v) in acc.iter_mut().zip(vals) {
                    *x += v;
                }
            }
        }
        if self.flushed_at == 0 {
            self.flushed_at = snap.ts;
        } else if snap.ts.saturating_sub(self.flushed_at) >= FLUSH_MS {
            if let Err(e) = self.flush() {
                eprintln!("{e}");
            }
            self.flushed_at = snap.ts;
        }
        if snap.ts.saturating_sub(self.pruned_at) >= HOUR {
            self.prune(snap.ts);
            self.pruned_at = snap.ts;
        }
    }

    /// Only apps near the top of at least one metric are worth a row.
    fn relevant(apps: &HashMap<String, AppSums>) -> HashSet<&String> {
        let mut keep = HashSet::new();
        let mut list: Vec<(&String, &AppSums)> = apps.iter().collect();
        for m in 0..APP_COLS.len() {
            list.sort_unstable_by(|a, b| b.1[m].total_cmp(&a.1[m]));
            keep.extend(list.iter().take(TOP_APPS).filter(|a| a.1[m] > 0.0).map(|a| a.0));
        }
        keep
    }

    pub fn flush(&mut self) -> Result<(), String> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let tx = self.db.unchecked_transaction().map_err(sql)?;
        {
            let marks = vec!["?"; COLS.len() + 2].join(",");
            let upd = COLS.map(|c| format!("{c}={c}+excluded.{c}")).join(",");
            let mut ins = tx.prepare(&format!("INSERT INTO samples(tier,t,{}) VALUES({marks}) ON CONFLICT(tier,t) DO UPDATE SET {upd}", COLS.join(","))).map_err(sql)?;
            let upd = APP_COLS.map(|c| format!("{c}={c}+excluded.{c}")).join(",");
            let mut ins_app = tx
                .prepare(&format!("INSERT INTO app_samples(tier,t,app,{}) VALUES(?,?,?,?,?,?,?,?,?) ON CONFLICT(tier,t,app) DO UPDATE SET {upd}", APP_COLS.join(",")))
                .map_err(sql)?;
            let mut put_app = tx.prepare("INSERT INTO apps(key,name,path) VALUES(?1,?2,?3) ON CONFLICT(key) DO UPDATE SET name=?2, path=?3 RETURNING id").map_err(sql)?;
            let mut ids: HashMap<&String, i64> = HashMap::new();
            for ((tier, t), b) in &self.pending {
                let mut p: Vec<f64> = vec![*tier as f64, *t as f64];
                p.extend_from_slice(&b.sums);
                ins.execute(rusqlite::params_from_iter(p)).map_err(sql)?;
                for key in Self::relevant(&b.apps) {
                    let id = match ids.get(key) {
                        Some(&id) => id,
                        None => {
                            let (name, path) = self.names.get(key).cloned().unwrap_or_else(|| (key.clone(), None));
                            let id: i64 = put_app.query_row(params![key, name, path], |r| r.get(0)).map_err(sql)?;
                            ids.insert(key, id);
                            id
                        }
                    };
                    let v = b.apps[key];
                    ins_app.execute(params![*tier as i64, *t as i64, id, v[0], v[1], v[2], v[3], v[4], v[5]]).map_err(sql)?;
                }
            }
        }
        tx.commit().map_err(sql)?;
        self.pending.clear();
        Ok(())
    }

    fn prune(&mut self, now: u64) {
        for (tier, (_, keep)) in TIERS.iter().enumerate() {
            let cut = now.saturating_sub(*keep) as i64;
            for table in ["samples", "app_samples"] {
                let _ = self.db.execute(&format!("DELETE FROM {table} WHERE tier=?1 AND t<?2"), params![tier as i64, cut]);
            }
        }
        let _ = self.db.execute("DELETE FROM apps WHERE id NOT IN (SELECT app FROM app_samples)", []);
        let _ = self.db.execute("DELETE FROM alerts WHERE ts<?1", params![now.saturating_sub(TIERS[2].1) as i64]);
    }

    /// Stored and not-yet-written rows of one tier in [from, to].
    fn rows(&self, tier: usize, from: u64, to: u64) -> Result<Vec<(u64, Sums)>, String> {
        let mut q = self.db.prepare_cached(&format!("SELECT t,{} FROM samples WHERE tier=?1 AND t BETWEEN ?2 AND ?3 ORDER BY t", COLS.join(","))).map_err(sql)?;
        let mut out = q
            .query_map(params![tier as i64, from as i64, to as i64], |r| {
                let mut s: Sums = [0.0; 18];
                for (i, v) in s.iter_mut().enumerate() {
                    *v = r.get(i + 1)?;
                }
                Ok((r.get::<_, i64>(0)? as u64, s))
            })
            .and_then(|rows| rows.collect::<rusqlite::Result<Vec<_>>>())
            .map_err(sql)?;
        out.extend(self.pending.iter().filter(|((tr, t), _)| *tr == tier && *t >= from && *t <= to).map(|((_, t), b)| (*t, b.sums)));
        Ok(out)
    }

    pub fn history(&self, metric: &str, range: &str, now: u64) -> Result<History, String> {
        let (tier, span, bucket) = match range {
            "live" => (0, 600_000, 10_000),
            "12h" => (1, 12 * HOUR, 120_000),
            "24h" => (1, 24 * HOUR, 240_000),
            "7d" => (2, 7 * 24 * HOUR, 1_800_000),
            "30d" => (2, 30 * 24 * HOUR, 7_200_000),
            _ => return Err("Unknown history range.".into()),
        };
        let from = now.saturating_sub(span);
        let mut merged: BTreeMap<u64, Sums> = BTreeMap::new();
        for (t, s) in self.rows(tier, from, now)? {
            let acc = merged.entry(t / bucket * bucket).or_insert([0.0; 18]);
            for (a, v) in acc.iter_mut().zip(s) {
                *a += v;
            }
        }
        let points = merged.into_iter().filter_map(|(t, s)| point(metric, &s).map(|(v, v2)| HistoryPoint { t, v, v2 })).collect();
        Ok(History { metric: metric.into(), range: range.into(), bucket_ms: bucket, from, to: now, points })
    }

    pub fn history_apps(&self, metric: &str, from: u64, to: u64, now: u64) -> Result<Vec<HistoryApp>, String> {
        let col = match metric {
            "cpu" => 0,
            "memory" => 1,
            "disk" => 2,
            "network" => 3,
            "gpu" => 4,
            "energy" => 5,
            _ => return Ok(Vec::new()), // temperature is not attributable to apps
        };
        let age = now.saturating_sub(from);
        let tier = if age <= TIERS[0].1 && to.saturating_sub(from) <= HOUR { 0 } else if age <= TIERS[1].1 { 1 } else { 2 };
        // include the bucket that `from` falls in
        let from = from / TIERS[tier].0 * TIERS[tier].0;
        let n: f64 = self.rows(tier, from, to)?.iter().map(|r| r.1[0]).sum();
        if n <= 0.0 {
            return Ok(Vec::new());
        }
        let mut totals: HashMap<String, (String, Option<String>, f64)> = HashMap::new();
        {
            let mut q = self
                .db
                .prepare_cached(&format!(
                    "SELECT a.key,a.name,a.path,SUM(s.{}) FROM app_samples s JOIN apps a ON a.id=s.app WHERE s.tier=?1 AND s.t BETWEEN ?2 AND ?3 GROUP BY a.id",
                    APP_COLS[col]
                ))
                .map_err(sql)?;
            let rows = q
                .query_map(params![tier as i64, from as i64, to as i64], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, r.get(2)?, r.get(3)?))))
                .and_then(|rows| rows.collect::<rusqlite::Result<Vec<_>>>())
                .map_err(sql)?;
            totals.extend(rows);
        }
        for ((tr, t), b) in &self.pending {
            if *tr != tier || *t < from || *t > to {
                continue;
            }
            for (key, v) in &b.apps {
                let e = totals.entry(key.clone()).or_insert_with(|| {
                    let (name, path) = self.names.get(key).cloned().unwrap_or_else(|| (key.clone(), None));
                    (name, path, 0.0)
                });
                e.2 += v[col];
            }
        }
        let mut out: Vec<HistoryApp> = totals.into_iter().filter(|(_, v)| v.2 > 0.0).map(|(id, (name, path, sum))| HistoryApp { id, name, path, value: sum / n }).collect();
        out.sort_by(|a, b| b.value.total_cmp(&a.value));
        out.truncate(8);
        Ok(out)
    }

    pub fn get_kv(&self, key: &str) -> Option<String> {
        self.db.query_row("SELECT value FROM kv WHERE key=?1", [key], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn set_kv(&self, key: &str, value: &str) {
        let _ = self.db.execute("INSERT INTO kv(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2", [key, value]);
    }

    /// Records an alert unless the same rule fired for the same app within the last hour.
    pub fn add_alert(&self, mut a: Alert) -> Option<Alert> {
        let last: Option<i64> = self
            .db
            .query_row("SELECT MAX(ts) FROM alerts WHERE rule=?1 AND COALESCE(app_id,'')=?2", params![a.rule, a.app_id.as_deref().unwrap_or("")], |r| r.get(0))
            .ok()
            .flatten();
        // the pressure rule is about the machine, whichever app happens to be largest
        let last = if a.rule == "pressure" { self.db.query_row("SELECT MAX(ts) FROM alerts WHERE rule='pressure'", [], |r| r.get(0)).ok().flatten() } else { last };
        if last.is_some_and(|t| a.ts.saturating_sub(t as u64) < HOUR) {
            return None;
        }
        self.db
            .execute(
                "INSERT INTO alerts(ts,rule,app_id,app_name,app_path,message) VALUES(?1,?2,?3,?4,?5,?6)",
                params![a.ts as i64, a.rule, a.app_id, a.app_name, a.app_path, a.message],
            )
            .ok()?;
        a.id = self.db.last_insert_rowid();
        Some(a)
    }

    pub fn alerts(&self) -> Result<Vec<Alert>, String> {
        let mut q = self.db.prepare("SELECT id,ts,rule,app_id,app_name,app_path,message FROM alerts ORDER BY ts DESC, id DESC LIMIT 50").map_err(sql)?;
        let rows = q
            .query_map([], |r| {
                Ok(Alert { id: r.get(0)?, ts: r.get::<_, i64>(1)? as u64, rule: r.get(2)?, app_id: r.get(3)?, app_name: r.get(4)?, app_path: r.get(5)?, message: r.get(6)? })
            })
            .and_then(|rows| rows.collect::<rusqlite::Result<Vec<_>>>())
            .map_err(sql)?;
        Ok(rows)
    }

    pub fn clear_alerts(&self) -> Result<(), String> {
        self.db.execute("DELETE FROM alerts", []).map(drop).map_err(sql)
    }

    /// Forgets samples and alerts; today's network totals are kept.
    pub fn clear(&mut self) -> Result<(), String> {
        self.pending.clear();
        self.db.execute_batch("DELETE FROM samples; DELETE FROM app_samples; DELETE FROM apps; DELETE FROM alerts; VACUUM; PRAGMA wal_checkpoint(TRUNCATE);").map_err(sql)
    }

    pub fn size(&self) -> u64 {
        ["", "-wal", "-shm"].iter().map(|s| std::fs::metadata(format!("{}{s}", self.path.display())).map_or(0, |m| m.len())).sum()
    }
}

/// Average of one metric's two series over a bucket, or `None` when it was never measured.
fn point(metric: &str, s: &Sums) -> Option<(f64, Option<f64>)> {
    let n = s[0];
    if n <= 0.0 {
        return None;
    }
    let avg = |i: usize| s[i] / n;
    let opt = |i: usize| (s[i + 1] > 0.0).then(|| s[i] / s[i + 1]);
    Some(match metric {
        "cpu" => (avg(1), Some(avg(2))),
        "memory" => (avg(3), Some(avg(4))),
        "disk" => (avg(5), Some(avg(6))),
        "network" => (avg(7), Some(avg(8))),
        "gpu" => (avg(9), None),
        "energy" => (opt(10)?, opt(12)),
        "temperature" => (opt(14)?, opt(16)),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{AppGroup, Snapshot};

    fn sample(ts: u64, cpu: f64) -> Sample {
        let mut s = Snapshot { ts, ..Default::default() };
        s.cpu.user = cpu;
        s.apps = vec![AppGroup { id: "/A.app".into(), name: "A".into(), cpu, ..Default::default() }];
        Sample { snapshot: s, procs: Vec::new() }
    }

    #[test]
    fn averages_merge_across_flushes() {
        let dir = std::env::temp_dir().join(format!("insideout-test-{}", std::process::id()));
        let mut st = Store::open(&dir).unwrap();
        let now = 1_800_000_000_000u64;
        st.record(&sample(now, 10.0));
        st.flush().unwrap();
        st.record(&sample(now + 2_000, 30.0));
        // one row on disk and one pending, same bucket
        let h = st.history("cpu", "live", now + 5_000).unwrap();
        assert_eq!(h.points.len(), 1);
        assert_eq!(h.points[0].v, 20.0);
        let apps = st.history_apps("cpu", now, now + 5_000, now + 5_000).unwrap();
        assert_eq!(apps[0].value, 20.0);
        assert!(st.history("temperature", "live", now + 5_000).unwrap().points.is_empty());
        st.flush().unwrap();
        assert_eq!(st.history("cpu", "24h", now + 5_000).unwrap().points[0].v, 20.0);
        let alert = Alert { id: 0, ts: now, rule: "cpu".into(), app_id: Some("/A.app".into()), app_name: None, app_path: None, message: "m".into() };
        assert!(st.add_alert(alert.clone()).is_some());
        assert!(st.add_alert(Alert { ts: now + 1_000, ..alert.clone() }).is_none());
        assert!(st.add_alert(Alert { ts: now + HOUR, ..alert }).is_some());
        st.clear().unwrap();
        assert!(st.alerts().unwrap().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
