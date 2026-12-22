//! Microsoft Store(MSIX)로 설치된 앱에서만 달라지는 것들.
//!
//! 실행 파일은 NSIS 설치본과 같습니다. 갈라지는 자리는 셋뿐입니다.
//!
//! - **자동 시작.** MSIX 앱이 HKCU\...\Run에 쓴 값은 앱 전용 레지스트리로
//!   돌려집니다. 앱은 '켜졌다'고 읽는데 Windows는 그 값을 보지 못해 로그인할 때
//!   아무 일도 일어나지 않습니다. 매니페스트의 StartupTask로 대신합니다.
//! - **알림.** NSIS 설치본은 시작 메뉴 바로가기에 적힌 AppUserModelID로 알림을
//!   보냅니다. 패키지 앱에는 그 ID가 없으므로 패키지의 ID로 보냅니다.
//! - **업데이트.** 스토어가 합니다. lib.rs가 업데이터를 아예 붙이지 않습니다.

use std::path::Path;
use std::sync::OnceLock;

/// 이 프로세스가 우리 MSIX 패키지에서 실행됐는지.
///
/// '패키지 정체성이 있는가'만 물으면 틀립니다. 다른 MSIX 앱이 띄운 프로세스는
/// 그 앱의 정체성을 물려받을 수 있어서, NSIS 설치본이 자기를 스토어 앱으로
/// 착각합니다. 그래서 실행 파일이 그 패키지 폴더 안에 있는지까지 봅니다.
pub fn is_packaged() -> bool {
    static PACKAGED: OnceLock<bool> = OnceLock::new();
    *PACKAGED.get_or_init(|| {
        let (Some(package), Ok(exe)) = (platform::package_path(), std::env::current_exe()) else {
            return false;
        };
        is_inside(&exe, &package)
    })
}

/// 앱을 다른 드라이브에 설치하면 패키지 폴더가 연결(junction)이 되어 같은 곳을
/// 가리키는 경로가 둘이 됩니다. 풀어 본 경로끼리도 견줍니다.
fn is_inside(exe: &Path, package: &Path) -> bool {
    if exe.starts_with(package) {
        return true;
    }
    match (exe.canonicalize(), package.canonicalize()) {
        (Ok(exe), Ok(package)) => exe.starts_with(package),
        _ => false,
    }
}

pub use platform::{autostart_enabled, notify, set_autostart};

#[cfg(windows)]
mod platform {
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;

    use windows::core::HSTRING;
    use windows::ApplicationModel::{StartupTask, StartupTaskState};
    use windows::UI::Notifications::{
        ToastNotification, ToastNotificationManager, ToastTemplateType,
    };
    use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, ERROR_SUCCESS};
    use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackagePath;

    /// windows/msix/AppxManifest.xml의 desktop:StartupTask TaskId와 같아야 합니다.
    const STARTUP_TASK_ID: &str = "GravityDueStartup";

    pub fn package_path() -> Option<PathBuf> {
        let mut len = 0u32;
        // 패키지가 아니면 여기서 APPMODEL_ERROR_NO_PACKAGE가 옵니다.
        if unsafe { GetCurrentPackagePath(&mut len, std::ptr::null_mut()) }
            != ERROR_INSUFFICIENT_BUFFER
        {
            return None;
        }
        let mut buf = vec![0u16; len as usize];
        if unsafe { GetCurrentPackagePath(&mut len, buf.as_mut_ptr()) } != ERROR_SUCCESS {
            return None;
        }
        // 길이에는 끝의 NUL이 들어 있습니다.
        let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        Some(PathBuf::from(std::ffi::OsString::from_wide(&buf[..end])))
    }

    fn startup_task() -> windows::core::Result<StartupTask> {
        StartupTask::GetAsync(&HSTRING::from(STARTUP_TASK_ID))?.get()
    }

    fn is_on(state: StartupTaskState) -> bool {
        state == StartupTaskState::Enabled || state == StartupTaskState::EnabledByPolicy
    }

    /// 끝날 때까지 기다립니다. **메인 스레드에서 부르지 않습니다.**
    pub fn autostart_enabled() -> Result<bool, String> {
        let state = startup_task()
            .and_then(|task| task.State())
            .map_err(|e| e.to_string())?;
        Ok(is_on(state))
    }

    /// 끝날 때까지 기다립니다. **메인 스레드에서 부르지 않습니다.**
    ///
    /// 사용자가 작업 관리자나 Windows 설정에서 끈 것은 앱이 다시 켤 수 없습니다.
    /// 오류가 아니라 '여전히 꺼짐'으로 돌아오므로, 결과를 보고 어디서 켜야
    /// 하는지 알려 줍니다.
    pub fn set_autostart(enabled: bool) -> Result<(), String> {
        let task = startup_task().map_err(|e| e.to_string())?;
        if !enabled {
            return task.Disable().map_err(|e| e.to_string());
        }

        let state = task
            .RequestEnableAsync()
            .and_then(|pending| pending.get())
            .map_err(|e| e.to_string())?;
        if is_on(state) {
            return Ok(());
        }
        Err(if state == StartupTaskState::DisabledByPolicy {
            "이 PC의 정책이 자동 실행을 막고 있습니다.".into()
        } else {
            "Windows에서 꺼 둔 상태입니다. Windows 설정 > 앱 > 시작 프로그램에서 GravityDue를 켜 주세요."
                .into()
        })
    }

    pub fn notify(title: &str, body: &str) -> Result<(), String> {
        show_toast(title, body).map_err(|e| e.to_string())
    }

    fn show_toast(title: &str, body: &str) -> windows::core::Result<()> {
        // 문자열을 XML에 끼워 넣지 않고 글자 노드로 붙입니다. 할 일 제목에 '<'나
        // '&'가 있어도 깨지지 않습니다.
        let xml = ToastNotificationManager::GetTemplateContent(ToastTemplateType::ToastText02)?;
        let lines = xml.GetElementsByTagName(&HSTRING::from("text"))?;
        for (i, text) in [title, body].into_iter().enumerate() {
            let node = xml.CreateTextNode(&HSTRING::from(text))?;
            lines.Item(i as u32)?.AppendChild(&node)?;
        }
        // ID를 넘기지 않으면 패키지의 AppUserModelID를 씁니다.
        ToastNotificationManager::CreateToastNotifier()?
            .Show(&ToastNotification::CreateToastNotification(&xml)?)
    }
}

/// 다른 플랫폼에는 스토어 버전이 없습니다. is_packaged가 언제나 false라 아래
/// 함수들은 불리지 않습니다.
#[cfg(not(windows))]
mod platform {
    const ONLY_WINDOWS: &str = "Microsoft Store 버전에서만 쓸 수 있습니다";

    pub fn package_path() -> Option<std::path::PathBuf> {
        None
    }

    pub fn autostart_enabled() -> Result<bool, String> {
        Err(ONLY_WINDOWS.into())
    }

    pub fn set_autostart(_enabled: bool) -> Result<(), String> {
        Err(ONLY_WINDOWS.into())
    }

    pub fn notify(_title: &str, _body: &str) -> Result<(), String> {
        Err(ONLY_WINDOWS.into())
    }
}

#[cfg(test)]
mod tests {
    use super::is_inside;
    use std::path::Path;

    #[test]
    fn exe_in_its_own_package() {
        assert!(is_inside(
            Path::new("/apps/minstaar.GravityDue_1.0.0.0/gravitydue.exe"),
            Path::new("/apps/minstaar.GravityDue_1.0.0.0"),
        ));
    }

    /// 다른 MSIX 앱이 띄운 NSIS 설치본
    #[test]
    fn exe_outside_an_inherited_package() {
        assert!(!is_inside(
            Path::new("/users/me/GravityDue/gravitydue.exe"),
            Path::new("/apps/Other_1.0.0.0"),
        ));
    }

    /// 이름이 앞부분만 같은 폴더는 안쪽이 아닙니다
    #[test]
    fn sibling_with_same_prefix() {
        assert!(!is_inside(
            Path::new("/apps/GravityDue2/gravitydue.exe"),
            Path::new("/apps/GravityDue"),
        ));
    }
}
