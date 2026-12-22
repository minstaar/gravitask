//! 할 일과 설정을 담는 JSON 파일.
//!
//! 저장 플러그인을 쓰지 않는 이유가 둘 있습니다. 플러그인은 파일을 그 자리에서
//! 덮어써서, 쓰는 도중에 컴퓨터가 꺼지면 반쪽 파일이 남습니다. 그리고 그 파일을
//! 못 읽으면 오류 없이 빈 상태로 시작합니다. 둘이 겹치면 다음 저장이 빈 내용을
//! 덮어쓰고, 적어 둔 할 일이 전부 사라집니다.
//!
//! 그래서 임시 파일에 다 쓴 뒤 이름을 바꿔 끼우고, 사본을 하나 두고, 켤 때 먼저
//! 확인합니다. 읽지 못한 파일은 절대로 덮어쓰지 않습니다.

use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread::sleep;
use std::time::{Duration, SystemTime};

use serde_json::{Map, Value};

/// 잃으면 되찾을 수 없는 파일(persist.ts). 사본을 둡니다.
const KEPT: [&str; 2] = ["gravitydue.json", "gravitydue-archive.json"];
/// 다시 받아 오면 되는 파일(persist.ts). 깨졌으면 버립니다.
const CACHE: &str = "gravitydue-calendar-cache.json";

/// 켜 둔 동안 사본을 새로 뜨는 간격
const BACKUP_EVERY: Duration = Duration::from_secs(60 * 60);

/// 백신이나 색인 프로그램이 잠깐 잡고 있을 때 다시 해 보는 횟수
const TRIES: u32 = 5;

type Entries = Map<String, Value>;

/// 켤 때 깨진 파일을 어떻게 했는지
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Recovery {
    /// 사본으로 되돌렸습니다
    Restored,
    /// 사본도 없어 새로 시작합니다. 깨진 파일은 옆에 남겨 두었습니다
    Lost,
}

pub struct Storage {
    dir: PathBuf,
    /// 읽고 고쳐 쓰는 동안 다른 저장이 끼어들지 않게 합니다
    lock: Mutex<()>,
    recovered: Vec<(&'static str, Recovery)>,
}

impl Storage {
    /// 파일을 확인하고 엽니다. 화면이 읽기 전에 불러야 합니다.
    pub fn open(dir: PathBuf) -> Self {
        let recovered = KEPT
            .iter()
            .filter_map(|name| check(&dir.join(name)).map(|how| (*name, how)))
            .collect();

        let cache = dir.join(CACHE);
        if let Err(Unread::Damaged(_)) = read(&cache) {
            let _ = fs::remove_file(&cache);
        }

        Self { dir, lock: Mutex::new(()), recovered }
    }

    pub fn recovered(&self) -> &[(&'static str, Recovery)] {
        &self.recovered
    }

    pub fn get(&self, file: &str, key: &str) -> Result<Option<Value>, String> {
        let path = self.path(file)?;
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        Ok(read_or_new(&path)?.0.remove(key))
    }

    /// `None`이면 지웁니다
    pub fn put(&self, file: &str, key: &str, value: Option<Value>) -> Result<(), String> {
        let path = self.path(file)?;
        let _guard = self.lock.lock().unwrap_or_else(|e| e.into_inner());
        let (mut entries, before) = read_or_new(&path)?;

        match value {
            Some(value) => {
                entries.insert(key.to_owned(), value);
            }
            None => {
                if entries.remove(key).is_none() {
                    return Ok(());
                }
            }
        }

        // 방금 제대로 읽은 내용이므로 사본으로 삼아도 됩니다.
        if KEPT.contains(&file) && !before.is_empty() && is_stale(&beside(&path, "bak")) {
            if let Err(err) = replace(&beside(&path, "bak"), &before) {
                log::warn!("{file} 사본을 만들지 못했습니다: {err}");
            }
        }

        let bytes = serde_json::to_vec_pretty(&entries).map_err(|e| e.to_string())?;
        replace(&path, &bytes).map_err(|e| format!("{file}에 쓰지 못했습니다: {e}"))
    }

    /// 화면이 아무 경로나 건네지 못하게 아는 이름만 받습니다
    fn path(&self, file: &str) -> Result<PathBuf, String> {
        if KEPT.contains(&file) || file == CACHE {
            Ok(self.dir.join(file))
        } else {
            Err(format!("모르는 파일입니다: {file}"))
        }
    }
}

enum Unread {
    Missing,
    /// 읽었는데 내용이 깨졌습니다
    Damaged(String),
    /// 읽지도 못했습니다. 내용은 멀쩡할 수 있습니다
    Io(io::Error),
}

fn read(path: &Path) -> Result<(Entries, Vec<u8>), Unread> {
    let bytes = patiently(|| fs::read(path)).map_err(|err| match err.kind() {
        ErrorKind::NotFound => Unread::Missing,
        _ => Unread::Io(err),
    })?;
    // 메모장으로 고치고 저장하면 앞에 BOM이 붙을 수 있습니다.
    let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    match serde_json::from_slice::<Entries>(text) {
        Ok(entries) => Ok((entries, bytes)),
        Err(err) => Err(Unread::Damaged(err.to_string())),
    }
}

/// 아직 없는 파일은 빈 것으로 봅니다. 못 읽은 파일은 오류입니다.
fn read_or_new(path: &Path) -> Result<(Entries, Vec<u8>), String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    match read(path) {
        Ok(found) => Ok(found),
        Err(Unread::Missing) => Ok(Default::default()),
        Err(Unread::Damaged(why)) => Err(format!("{name} 파일이 손상되었습니다: {why}")),
        Err(Unread::Io(err)) => Err(format!("{name} 파일을 읽지 못했습니다: {err}")),
    }
}

/// 켤 때 한 번. 멀쩡하면 사본을 새로 뜨고, 깨졌으면 사본으로 되돌립니다.
fn check(path: &Path) -> Option<Recovery> {
    let backup = beside(path, "bak");
    match read(path) {
        Ok((_, bytes)) => {
            let _ = replace(&backup, &bytes);
            None
        }
        Err(Unread::Damaged(_)) => {
            // 버리지 않습니다. 사람이 열어 보면 건질 것이 있을 수 있습니다.
            let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
            patiently(|| fs::rename(path, beside(path, &format!("damaged-{stamp}")))).ok()?;
            match read(&backup) {
                Ok((_, bytes)) if replace(path, &bytes).is_ok() => Some(Recovery::Restored),
                _ => Some(Recovery::Lost),
            }
        }
        Err(_) => None,
    }
}

/// 임시 파일에 다 쓰고 디스크에 내려보낸 뒤 이름을 바꿉니다. 어느 순간에
/// 꺼져도 예전 내용이나 새 내용 중 하나가 온전히 남습니다.
pub(crate) fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let temp = beside(path, "tmp");
    patiently(|| {
        let mut file = File::create(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()
    })?;
    patiently(|| fs::rename(&temp, path))
}

pub(crate) fn patiently<T>(mut work: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut tried = 1;
    loop {
        match work() {
            Err(err) if err.kind() != ErrorKind::NotFound && tried < TRIES => {
                sleep(Duration::from_millis(20 * u64::from(tried)));
                tried += 1;
            }
            done => return done,
        }
    }
}

pub(crate) fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_owned();
    name.push(".");
    name.push(suffix);
    path.with_file_name(name)
}

fn is_stale(backup: &Path) -> bool {
    fs::metadata(backup)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|at| SystemTime::now().duration_since(at).ok())
        .is_none_or(|age| age > BACKUP_EVERY)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const MAIN: &str = KEPT[0];

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gravitydue-storage-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn keeps_what_was_written() {
        let dir = folder("roundtrip");
        let s = Storage::open(dir.clone());
        assert_eq!(s.get(MAIN, "a").unwrap(), None);
        s.put(MAIN, "a", Some(json!([1, 2]))).unwrap();
        s.put(MAIN, "b", Some(json!(true))).unwrap();
        s.put(MAIN, "b", None).unwrap();
        let again = Storage::open(dir);
        assert!(again.recovered().is_empty());
        assert_eq!(again.get(MAIN, "a").unwrap(), Some(json!([1, 2])));
        assert_eq!(again.get(MAIN, "b").unwrap(), None);
    }

    #[test]
    fn restores_damaged_files_from_backup() {
        for (name, damage) in [
            ("cut", (|b| b[..b.len() / 2].to_vec()) as fn(Vec<u8>) -> Vec<u8>),
            ("empty", |_| Vec::new()),
            ("zeros", |b| vec![0; b.len()]),
        ] {
            let dir = folder(name);
            Storage::open(dir.clone()).put(MAIN, "tasks", Some(json!(["하나"]))).unwrap();
            Storage::open(dir.clone());
            let path = dir.join(MAIN);
            fs::write(&path, damage(fs::read(&path).unwrap())).unwrap();

            let s = Storage::open(dir.clone());
            assert_eq!(s.recovered(), [(MAIN, Recovery::Restored)], "{name}");
            assert_eq!(s.get(MAIN, "tasks").unwrap(), Some(json!(["하나"])), "{name}");
            let kept = fs::read_dir(&dir).unwrap().flatten();
            assert!(kept.into_iter().any(|f| f.file_name().to_string_lossy().contains("damaged")));
        }
    }

    #[test]
    fn starts_over_without_a_backup_but_keeps_the_damaged_file() {
        let dir = folder("lost");
        fs::write(dir.join(MAIN), "{\"tasks\": [").unwrap();
        let s = Storage::open(dir.clone());
        assert_eq!(s.recovered(), [(MAIN, Recovery::Lost)]);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        s.put(MAIN, "a", Some(json!(1))).unwrap();
    }

    #[test]
    fn never_overwrites_a_file_it_cannot_read() {
        let dir = folder("midrun");
        let s = Storage::open(dir.clone());
        s.put(MAIN, "a", Some(json!(1))).unwrap();
        fs::write(dir.join(MAIN), "반쪽").unwrap();
        assert!(s.get(MAIN, "a").is_err());
        assert!(s.put(MAIN, "a", Some(json!(2))).is_err());
        assert_eq!(fs::read_to_string(dir.join(MAIN)).unwrap(), "반쪽");
    }

    #[test]
    fn parallel_writes_all_survive() {
        let s = Storage::open(folder("parallel"));
        std::thread::scope(|scope| {
            for i in 0..16 {
                let s = &s;
                scope.spawn(move || s.put(MAIN, &format!("k{i}"), Some(json!(i))).unwrap());
            }
        });
        for i in 0..16 {
            assert_eq!(s.get(MAIN, &format!("k{i}")).unwrap(), Some(json!(i)));
        }
    }

    #[test]
    fn refuses_unknown_files_and_drops_a_broken_cache() {
        let dir = folder("names");
        fs::write(dir.join(CACHE), "x").unwrap();
        let s = Storage::open(dir.clone());
        assert!(!dir.join(CACHE).exists());
        assert!(s.recovered().is_empty());
        assert!(s.get("../other.json", "a").is_err());
    }
}
