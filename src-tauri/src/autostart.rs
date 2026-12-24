//! 설치본의 자동 실행을 켜기 전에 하는 일(Windows). 스토어 버전은 StartupTask를
//! 쓰므로 여기를 거치지 않습니다(packaged.rs).

use windows_registry::{Result, CURRENT_USER};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

/// 로그인할 때 실행할 프로그램을 적는 `Run` 키가 없으면 만듭니다.
///
/// 이 키는 없을 수 있습니다(예: Windows Server 2025의 새 계정). 자동 실행
/// 플러그인은 있는 키를 열기만 해서, 없으면 "파일을 찾을 수 없습니다"로
/// 실패합니다. 키가 이미 있으면 열었다가 닫을 뿐이라 다른 프로그램이 적어 둔
/// 값은 그대로 남습니다.
pub fn ensure_run_key() -> Result<()> {
    ensure_key(RUN_KEY)
}

fn ensure_key(path: &str) -> Result<()> {
    CURRENT_USER.create(path).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 없으면_만들고_있으면_그대로_둔다() {
        // 실제 Run 키는 건드리지 않습니다.
        let root = format!(r"Software\gravitydue-test-{}", std::process::id());
        let path = format!(r"{root}\CurrentVersion\Run");
        assert!(CURRENT_USER.open(&path).is_err());

        ensure_key(&path).unwrap();
        let key = CURRENT_USER.create(&path).unwrap();
        key.set_string("Other", r"C:\other.exe").unwrap();

        ensure_key(&path).unwrap();
        let kept = CURRENT_USER.open(&path).unwrap().get_string("Other");
        CURRENT_USER.remove_tree(&root).unwrap();
        assert_eq!(kept.unwrap(), r"C:\other.exe");
    }
}
