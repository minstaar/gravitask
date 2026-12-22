//! 이름을 바꾸기 전(Gravitask 1.0.x까지)의 데이터를 새 폴더로 가져옵니다.
//!
//! 앱 식별자가 바뀌면 데이터 폴더도 바뀝니다. 아무것도 하지 않으면 업데이트한
//! 사람에게는 적어 둔 할 일이 전부 사라진 것으로 보입니다.
//!
//! 예전 폴더는 읽기만 합니다. 옮기다 실패해도, 예전 버전으로 돌아가도 원본이
//! 그대로 있습니다. 실패하면 빈 위젯으로 시작하지 않고 멈춥니다. 빈 채로 켜지면
//! 새 파일이 생기고, 그러면 다음에는 이미 옮긴 것으로 보여 다시 시도하지 않습니다.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use crate::storage::{beside, patiently, replace};

/// (예전 이름, 새 이름). 할 일 파일이 맨 끝입니다. 이 파일이 있으면 다 옮긴 것입니다.
const FILES: [(&str, &str); 6] = [
    // macOS만 씁니다(ics.rs).
    ("calendar-urls.json", "calendar-urls.json"),
    ("gravitask-archive.json.bak", "gravitydue-archive.json.bak"),
    ("gravitask-archive.json", "gravitydue-archive.json"),
    (".window-state.json", ".window-state.json"),
    ("gravitask.json.bak", "gravitydue.json.bak"),
    ("gravitask.json", MAIN),
];
const MAIN: &str = "gravitydue.json";
/// 다시 받아 오면 되므로 못 옮겨도 넘어갑니다.
const CACHE: (&str, &str) = ("gravitask-calendar-cache.json", "gravitydue-calendar-cache.json");
/// 옮기는 동안만 있는 표시. 남아 있으면 지난번에 도중에 꺼진 것입니다.
const MOVING: &str = "from-gravitask";

/// 창과 플러그인이 새 폴더를 만지기 전에 부릅니다.
pub fn run(identifier: &str) -> io::Result<()> {
    let Some(base) = dirs::data_dir() else {
        return Ok(());
    };
    // 시험용 식별자(….gravitydue.msixtest)도 저마다의 예전 폴더와 짝이 맞습니다.
    let old = identifier.replacen("gravitydue", "gravitask", 1);
    bring(&base.join(old), &base.join(identifier))
}

fn bring(old: &Path, new: &Path) -> io::Result<()> {
    let moving = beside(&new.join(MAIN), MOVING);
    if new.join(MAIN).exists() {
        let _ = fs::remove_file(&moving);
        return Ok(());
    }
    // 할 일 파일만 없고 다른 것은 있으면 이미 쓰던 폴더입니다. 예전 것으로 덮지 않습니다.
    if !moving.exists() && FILES.iter().any(|(_, name)| new.join(name).exists()) {
        return Ok(());
    }
    if !FILES.iter().any(|(name, _)| old.join(name).exists()) {
        return Ok(());
    }

    fs::create_dir_all(new)?;
    fs::write(&moving, b"")?;
    let done = copy_all(old, new);
    if done.is_err() {
        // 여기까지 온 새 폴더의 파일은 모두 방금 만든 사본입니다.
        for (_, name) in FILES.iter().chain([&CACHE]) {
            let _ = fs::remove_file(new.join(name));
        }
    }
    let _ = fs::remove_file(&moving);
    done
}

fn copy_all(old: &Path, new: &Path) -> io::Result<()> {
    let _ = copy(&old.join(CACHE.0), &new.join(CACHE.1));
    // 가져오기 전에 떠 둔 사본들. 원본이 남으므로 못 옮겨도 잃지 않습니다.
    if let Ok(files) = fs::read_dir(old.join("backups")) {
        for file in files.flatten() {
            let _ = copy(&file.path(), &new.join("backups").join(file.file_name()));
        }
    }
    for (from, to) in FILES {
        copy(&old.join(from), &new.join(to))
            .map_err(|err| io::Error::new(err.kind(), format!("{from}: {err}")))?;
    }
    Ok(())
}

/// 없는 파일은 건너뜁니다. 쓴 뒤에 다시 읽어 원본과 같은지 봅니다.
fn copy(from: &Path, to: &Path) -> io::Result<()> {
    let bytes = match patiently(|| fs::read(from)) {
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(()),
        read => read?,
    };
    replace(to, &bytes)?;
    #[cfg(unix)]
    fs::set_permissions(to, fs::metadata(from)?.permissions())?;
    if patiently(|| fs::read(to))? != bytes {
        return Err(io::Error::new(ErrorKind::InvalidData, "옮긴 내용이 원본과 다릅니다"));
    }
    Ok(())
}

/// 창이 뜨기 전이라 화면 대신 Windows 메시지 상자로 알립니다.
pub fn explain(err: &io::Error) {
    let text = format!(
        "이전 버전(Gravitask)의 할 일을 옮기지 못했습니다. 원래 파일은 그대로 있습니다.\n\n\
         디스크 공간을 확인한 뒤 GravityDue를 다시 실행해 주세요.\n\n{err}"
    );
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK, MB_SETFOREGROUND};
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (text, title) = (wide(&text), wide("GravityDue"));
        unsafe {
            MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONERROR | MB_SETFOREGROUND);
        }
    }
    #[cfg(not(windows))]
    eprintln!("{text}");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// 예전 폴더를 채워 (예전, 새) 경로를 돌려줍니다. 새 폴더는 아직 없습니다.
    fn folders(name: &str) -> (PathBuf, PathBuf) {
        let base = std::env::temp_dir().join(format!("gravitydue-migrate-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let old = base.join("old");
        fs::create_dir_all(old.join("backups")).unwrap();
        for (file, text) in [
            ("gravitask.json", "{\"할 일\":1}"),
            ("gravitask.json.bak", "{\"할 일\":0}"),
            ("gravitask-archive.json", "{\"기록\":1}"),
            ("gravitask-calendar-cache.json", "{}"),
            (".window-state.json", "{\"x\":3}"),
            ("backups/before-import.json", "{\"전\":1}"),
        ] {
            fs::write(old.join(file), text).unwrap();
        }
        (old, base.join("new"))
    }

    fn text(dir: &Path, file: &str) -> String {
        fs::read_to_string(dir.join(file)).unwrap()
    }

    fn count(dir: &Path) -> usize {
        fs::read_dir(dir).unwrap().count()
    }

    #[test]
    fn brings_everything_and_keeps_the_original() {
        let (old, new) = folders("all");
        bring(&old, &new).unwrap();
        assert_eq!(text(&new, "gravitydue.json"), "{\"할 일\":1}");
        assert_eq!(text(&new, "gravitydue.json.bak"), "{\"할 일\":0}");
        assert_eq!(text(&new, "gravitydue-archive.json"), "{\"기록\":1}");
        assert_eq!(text(&new, ".window-state.json"), "{\"x\":3}");
        assert_eq!(text(&new, "backups/before-import.json"), "{\"전\":1}");
        assert_eq!((count(&new), count(&old)), (6, 6));
        assert_eq!(text(&old, "gravitask.json"), "{\"할 일\":1}");
    }

    #[test]
    fn never_replaces_newer_data() {
        let (old, new) = folders("newer");
        bring(&old, &new).unwrap();
        fs::write(new.join(MAIN), "새로 적음").unwrap();
        bring(&old, &new).unwrap();
        assert_eq!(text(&new, MAIN), "새로 적음");

        // 할 일 파일만 사라졌을 때도 예전 것으로 되돌리지 않습니다.
        fs::write(new.join("gravitydue-archive.json"), "새 기록").unwrap();
        fs::remove_file(new.join(MAIN)).unwrap();
        bring(&old, &new).unwrap();
        assert!(!new.join(MAIN).exists());
        assert_eq!(text(&new, "gravitydue-archive.json"), "새 기록");
    }

    #[test]
    fn finishes_an_interrupted_move() {
        let (old, new) = folders("cut");
        fs::create_dir_all(&new).unwrap();
        fs::write(beside(&new.join(MAIN), MOVING), "").unwrap();
        fs::write(new.join("gravitydue-archive.json"), "반쪽").unwrap();
        bring(&old, &new).unwrap();
        assert_eq!(text(&new, "gravitydue-archive.json"), "{\"기록\":1}");
        assert_eq!(text(&new, MAIN), "{\"할 일\":1}");
        assert!(!beside(&new.join(MAIN), MOVING).exists());
    }

    #[test]
    fn a_failed_move_leaves_nothing_behind_and_can_be_retried() {
        let (old, new) = folders("fail");
        // 읽을 수 없는 할 일 파일을 폴더로 흉내 냅니다.
        fs::rename(old.join("gravitask.json"), old.join("saved")).unwrap();
        fs::create_dir(old.join("gravitask.json")).unwrap();
        assert!(bring(&old, &new).is_err());
        assert!(FILES.iter().all(|(_, name)| !new.join(name).exists()));
        assert_eq!(text(&old, "gravitask-archive.json"), "{\"기록\":1}");

        fs::remove_dir(old.join("gravitask.json")).unwrap();
        fs::rename(old.join("saved"), old.join("gravitask.json")).unwrap();
        bring(&old, &new).unwrap();
        assert_eq!(text(&new, MAIN), "{\"할 일\":1}");
    }

    #[test]
    fn does_nothing_for_a_new_user() {
        let (old, new) = folders("none");
        fs::remove_dir_all(&old).unwrap();
        bring(&old, &new).unwrap();
        assert!(!new.exists());
    }
}
