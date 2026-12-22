//! 내보낸 할 일을 파일로 적습니다. 무엇을 담을지는 프런트가 정합니다(transfer.ts).

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

/// `<stem>.json`에 씁니다. 이미 있으면 `<stem> (2).json`처럼 번호를 붙입니다.
///
/// 덮어쓰지 않습니다. 하루에 두 번 내보냈다고 앞의 백업이 사라지면 안 됩니다.
pub fn write_new(dir: &Path, stem: &str, text: &str) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|e| format!("폴더를 만들지 못했습니다: {e}"))?;
    for n in 1..1000 {
        let name = if n == 1 {
            format!("{stem}.json")
        } else {
            format!("{stem} ({n}).json")
        };
        let path = dir.join(name);
        let mut file = match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("파일을 만들지 못했습니다: {e}")),
        };
        if let Err(e) = file.write_all(text.as_bytes()).and_then(|()| file.sync_all()) {
            // 잘린 파일을 백업처럼 남겨 두지 않습니다.
            drop(file);
            let _ = fs::remove_file(&path);
            return Err(format!("파일을 쓰지 못했습니다: {e}"));
        }
        return Ok(path);
    }
    Err("같은 이름의 파일이 너무 많습니다".into())
}

#[cfg(test)]
mod tests {
    use super::write_new;
    use std::fs;

    #[test]
    fn numbers_instead_of_overwriting() {
        let dir = std::env::temp_dir().join(format!("gravitydue-backup-{}", std::process::id()));
        let first = write_new(&dir, "GravityDue-2026-12-22", "하나").unwrap();
        let second = write_new(&dir, "GravityDue-2026-12-22", "둘").unwrap();
        assert_eq!(first.file_name().unwrap(), "GravityDue-2026-12-22.json");
        assert_eq!(second.file_name().unwrap(), "GravityDue-2026-12-22 (2).json");
        assert_eq!(fs::read_to_string(&first).unwrap(), "하나");
        assert_eq!(fs::read_to_string(&second).unwrap(), "둘");
        fs::remove_dir_all(&dir).unwrap();
    }
}
