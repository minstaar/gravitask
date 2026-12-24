//! 위젯을 불러오는 전역 단축키.
//!
//! 어디서든 할 일을 적을 수 있어야 합니다. 위젯을 클릭하러 가야 한다면 "나중에
//! 적어야지"로 새는 항목이 생깁니다.
//!
//! 전역 단축키는 Windows에서 한 프로그램만 가질 수 있습니다. 그래서 '켜 두었다'와
//! '실제로 듣고 있다'가 다를 수 있고, 둘을 따로 들고 있습니다. 등록에 실패했다고
//! 사용자가 끈 것으로 적거나, 비어 있는 다른 조합을 마음대로 잡지 않습니다.

use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

use crate::storage::Storage;

pub const DEFAULT_KEYS: &str = "Ctrl+Alt+G";

/// 할 일과 같은 파일에 둡니다. 화면이 뜨기 전에 읽어야 해서 여기서 직접 다룹니다.
///
/// 백업 파일에는 넣지 않습니다. 어떤 조합이 비어 있는지는 PC마다 다릅니다.
const FILE: &str = "gravitydue.json";
const KEY: &str = "reminder-widget:shortcut:v1";

/// 사용자가 정한 것
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Saved {
    enabled: bool,
    keys: String,
}

impl Default for Saved {
    fn default() -> Self {
        Self { enabled: true, keys: DEFAULT_KEYS.to_owned() }
    }
}

/// 설정 화면에 보내는 상태
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    enabled: bool,
    keys: String,
    default_keys: &'static str,
    /// 지금 실제로 듣고 있는지
    active: bool,
    /// 켜 두었는데 듣지 못하는 이유
    problem: Option<String>,
}

/// 조합을 Windows에 맡기고 돌려받는 쪽. 시험에서는 가짜를 끼웁니다.
trait Keys {
    fn register(&self, keys: &str) -> Result<(), String>;
    fn unregister(&self, keys: &str) -> Result<(), String>;
}

#[derive(Default)]
struct Current {
    saved: Saved,
    /// 지금 듣고 있는 조합
    active: Option<String>,
    problem: Option<String>,
}

impl Current {
    fn status(&self) -> Status {
        Status {
            enabled: self.saved.enabled,
            keys: self.saved.keys.clone(),
            default_keys: DEFAULT_KEYS,
            active: self.active.is_some(),
            problem: self.problem.clone(),
        }
    }

    /// 켤 때 한 번. 실패해도 저장된 설정은 바꾸지 않습니다. 다음에 켤 때 다시 해 봅니다.
    fn start(&mut self, saved: Result<Option<Saved>, String>, os: &impl Keys) {
        match saved {
            Ok(saved) => self.saved = saved.unwrap_or_default(),
            // 꺼 두었을 수도 있으므로 기본 조합을 대신 잡지 않습니다.
            Err(_) => {
                self.problem = Some("단축키 설정을 읽지 못했습니다. 다시 정해 주세요.".to_owned());
                return;
            }
        }
        if self.saved.enabled {
            match take(os, &self.saved.keys) {
                Ok(()) => self.active = Some(self.saved.keys.clone()),
                Err(why) => self.problem = Some(why),
            }
        }
    }

    fn set(
        &mut self,
        want: Saved,
        os: &impl Keys,
        save: &impl Fn(&Saved) -> Result<(), String>,
    ) -> Result<(), String> {
        if !want.enabled {
            return self.turn_off(os, save);
        }
        let keys = normalize(&want.keys)?;
        let want = Saved { enabled: true, keys };

        if self.active.as_ref() == Some(&want.keys) {
            return Ok(());
        }

        // 새 조합을 먼저 얻습니다. 쓰던 것을 먼저 놓으면, 새것을 못 얻었을 때 그사이
        // 다른 프로그램이 가져가 둘 다 잃을 수 있습니다.
        if let Err(why) = take(os, &want.keys) {
            // 쓰던 조합이 있거나 다른 조합으로 바꾸려던 것이면 없던 일로 합니다.
            if self.active.is_some() || want.keys != self.saved.keys {
                return Err(why);
            }
            // 꺼 둔 것을 켰는데 못 얻었습니다. 켜 둔 것으로 적어야 조합을 바꾸거나
            // 다시 시도할 수 있습니다.
            self.store(want, save)?;
            self.problem = Some(why);
            return Ok(());
        }

        let before = self.saved.clone();
        if let Err(why) = self.store(want.clone(), save) {
            give_back(os, &want.keys);
            return Err(why);
        }
        if let Some(old) = &self.active {
            if let Err(why) = os.unregister(old) {
                log::error!("쓰던 단축키를 해제하지 못했습니다: {why}");
                give_back(os, &want.keys);
                let _ = self.store(before, save);
                return Err("쓰던 단축키를 해제하지 못해 바꾸지 않았습니다.".to_owned());
            }
        }
        self.active = Some(want.keys);
        self.problem = None;
        Ok(())
    }

    /// 조합은 기억해 둡니다. 다시 켰을 때 정해 둔 것이 돌아와야 합니다.
    fn turn_off(
        &mut self,
        os: &impl Keys,
        save: &impl Fn(&Saved) -> Result<(), String>,
    ) -> Result<(), String> {
        let before = self.saved.clone();
        self.store(Saved { enabled: false, ..before.clone() }, save)?;
        if let Some(keys) = &self.active {
            if let Err(why) = os.unregister(keys) {
                log::error!("단축키를 해제하지 못했습니다: {why}");
                let _ = self.store(before, save);
                return Err("단축키를 해제하지 못했습니다. 앱을 다시 시작한 뒤 꺼 주세요.".to_owned());
            }
        }
        self.active = None;
        self.problem = None;
        Ok(())
    }

    fn store(
        &mut self,
        next: Saved,
        save: &impl Fn(&Saved) -> Result<(), String>,
    ) -> Result<(), String> {
        save(&next).map_err(|why| {
            log::error!("단축키 설정을 저장하지 못했습니다: {why}");
            "단축키 설정을 저장하지 못했습니다.".to_owned()
        })?;
        self.saved = next;
        Ok(())
    }
}

/// 조합 하나를 얻습니다. 실패한 이유는 사용자가 할 수 있는 일로 적습니다.
fn take(os: &impl Keys, keys: &str) -> Result<(), String> {
    let keys = normalize(keys)?;
    os.register(&keys).map_err(|why| {
        log::warn!("전역 단축키 {keys} 등록 실패: {why}");
        format!("다른 프로그램이 {keys} 조합을 쓰고 있습니다. 다른 조합으로 바꿔 주세요.")
    })
}

fn give_back(os: &impl Keys, keys: &str) {
    if let Err(why) = os.unregister(keys) {
        log::error!("등록한 단축키를 되돌리지 못했습니다: {why}");
    }
}

/// 받아도 되는 조합인지 보고 `Ctrl+Alt+Shift+G` 순서로 맞춥니다.
///
/// `Ctrl`, `Alt`, `Shift` 중 둘 이상이 있어야 합니다. 하나만 받으면 `Ctrl+C`나
/// `Alt+F4`가 모든 프로그램에서 먹통이 됩니다. Windows 키 조합과 F12는 Windows가
/// 쓰므로 받지 않습니다. 화면(shortcut.ts)과 같은 규칙입니다.
fn normalize(keys: &str) -> Result<String, String> {
    let bad = || "Ctrl, Alt, Shift 중 두 개 이상과 글자, 숫자, F1~F11 중 하나를 함께 눌러 주세요.".to_owned();
    let mut parts: Vec<&str> = keys.split('+').collect();
    let main = parts.pop().ok_or_else(bad)?;

    let function = main.strip_prefix('F').and_then(|n| n.parse::<u8>().ok());
    let is_main = match main.as_bytes() {
        [c] => c.is_ascii_uppercase() || c.is_ascii_digit(),
        _ => function.is_some_and(|n| (1..=11).contains(&n) && main == format!("F{n}")),
    };
    let order = ["Ctrl", "Alt", "Shift"];
    let held: Vec<&str> = order.into_iter().filter(|m| parts.contains(m)).collect();
    if !is_main || held.len() < 2 || held.len() != parts.len() {
        return Err(bad());
    }
    Ok(format!("{}+{main}", held.join("+")))
}

impl Keys for AppHandle {
    fn register(&self, keys: &str) -> Result<(), String> {
        let shortcut = keys.parse::<Shortcut>().map_err(|e| e.to_string())?;
        self.global_shortcut().register(shortcut).map_err(|e| e.to_string())
    }

    fn unregister(&self, keys: &str) -> Result<(), String> {
        let shortcut = keys.parse::<Shortcut>().map_err(|e| e.to_string())?;
        self.global_shortcut().unregister(shortcut).map_err(|e| e.to_string())
    }
}

/// 등록과 해제는 메인 스레드에서 끝나기를 기다립니다. 메인 스레드에서 이 잠금을
/// 기다리면 서로 멈추므로, 아래 명령은 모두 메인 스레드 밖에서 돕니다.
#[derive(Default)]
pub struct ShortcutState(Mutex<Current>);

/// setup에서 한 번 부릅니다.
pub fn start(app: &AppHandle) {
    let saved = app.state::<Storage>().get(FILE, KEY).and_then(|value| {
        value
            .map(|v| serde_json::from_value::<Saved>(v).map_err(|e| e.to_string()))
            .transpose()
    });
    if let Err(why) = &saved {
        log::error!("단축키 설정을 읽지 못했습니다: {why}");
    }
    let state = ShortcutState::default();
    state.0.lock().unwrap_or_else(|e| e.into_inner()).start(saved, app);
    app.manage(state);
}

#[tauri::command(async)]
pub fn shortcut_status(state: tauri::State<'_, ShortcutState>) -> Status {
    state.0.lock().unwrap_or_else(|e| e.into_inner()).status()
}

/// 켜고 끄거나 조합을 바꿉니다. 실패하면 쓰던 조합이 그대로 남습니다.
#[tauri::command(async)]
pub fn set_shortcut(
    app: AppHandle,
    state: tauri::State<'_, ShortcutState>,
    enabled: bool,
    keys: String,
) -> Result<Status, String> {
    let mut current = state.0.lock().unwrap_or_else(|e| e.into_inner());
    current.set(Saved { enabled, keys }, &app, &|saved| {
        let value = serde_json::to_value(saved).map_err(|e| e.to_string())?;
        app.state::<Storage>().put(FILE, KEY, Some(value))
    })?;
    Ok(current.status())
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::collections::HashSet;

    use super::*;

    /// 다른 프로그램이 쥔 조합과 우리가 쥔 조합
    #[derive(Default)]
    struct Fake {
        taken: RefCell<HashSet<String>>,
        ours: RefCell<HashSet<String>>,
        stuck: Cell<bool>,
    }

    impl Fake {
        fn taken(keys: &[&str]) -> Self {
            let fake = Self::default();
            fake.taken.borrow_mut().extend(keys.iter().map(|k| k.to_string()));
            fake
        }

        fn ours(&self) -> Vec<String> {
            self.ours.borrow().iter().cloned().collect()
        }
    }

    impl Keys for Fake {
        fn register(&self, keys: &str) -> Result<(), String> {
            if self.taken.borrow().contains(keys) || !self.ours.borrow_mut().insert(keys.to_owned()) {
                return Err("already registered".to_owned());
            }
            Ok(())
        }

        fn unregister(&self, keys: &str) -> Result<(), String> {
            if self.stuck.get() || !self.ours.borrow_mut().remove(keys) {
                return Err("not registered".to_owned());
            }
            Ok(())
        }
    }

    fn on(keys: &str) -> Saved {
        Saved { enabled: true, keys: keys.to_owned() }
    }

    fn off() -> Saved {
        Saved { enabled: false, keys: String::new() }
    }

    fn started(saved: Option<Saved>, os: &Fake) -> Current {
        let mut current = Current::default();
        current.start(Ok(saved), os);
        current
    }

    const SAVED: fn(&Saved) -> Result<(), String> = |_| Ok(());
    const DISK_FULL: fn(&Saved) -> Result<(), String> = |_| Err("disk full".to_owned());

    #[test]
    fn starts_with_default() {
        let os = Fake::default();
        let current = started(None, &os);
        assert_eq!(os.ours(), ["Ctrl+Alt+G"]);
        assert!(current.status().active);
    }

    #[test]
    fn change_releases_the_old_one() {
        let os = Fake::default();
        let mut current = started(None, &os);
        current.set(on("Alt+Ctrl+Shift+K"), &os, &SAVED).unwrap();
        assert_eq!(os.ours(), ["Ctrl+Alt+Shift+K"]);
        assert_eq!(current.saved, on("Ctrl+Alt+Shift+K"));

        // 다시 켰을 때
        let os = Fake::default();
        started(Some(current.saved), &os);
        assert_eq!(os.ours(), ["Ctrl+Alt+Shift+K"]);
    }

    #[test]
    fn conflict_keeps_the_old_one() {
        let os = Fake::taken(&["Ctrl+Alt+K"]);
        let mut current = started(None, &os);
        assert!(current.set(on("Ctrl+Alt+K"), &os, &SAVED).unwrap_err().contains("다른 프로그램"));
        assert_eq!(os.ours(), ["Ctrl+Alt+G"]);
        assert_eq!(current.status(), started(None, &Fake::default()).status());
    }

    #[test]
    fn off_releases_and_remembers() {
        let os = Fake::default();
        let mut current = started(Some(on("Ctrl+Alt+K")), &os);
        current.set(off(), &os, &SAVED).unwrap();
        assert!(os.ours().is_empty());
        let status = current.status();
        assert!(!status.enabled && !status.active && status.problem.is_none());
        assert_eq!(status.keys, "Ctrl+Alt+K");

        // 꺼 둔 채로 다시 켜도 잡지 않습니다
        let os = Fake::default();
        assert_eq!(started(Some(current.saved), &os).status(), status);
        assert!(os.ours().is_empty());
    }

    #[test]
    fn failed_start_is_not_off() {
        let os = Fake::taken(&["Ctrl+Alt+G"]);
        let mut current = started(None, &os);
        let status = current.status();
        assert!(status.enabled && !status.active && status.problem.is_some());
        assert!(os.ours().is_empty());

        // 상대가 놓은 뒤 다시 시도
        os.taken.borrow_mut().clear();
        current.set(on("Ctrl+Alt+G"), &os, &SAVED).unwrap();
        assert!(current.status().active && current.status().problem.is_none());
    }

    #[test]
    fn turning_on_while_taken_can_be_fixed() {
        let os = Fake::taken(&["Ctrl+Alt+G"]);
        let mut current = started(Some(Saved { enabled: false, ..Saved::default() }), &os);
        current.set(on("Ctrl+Alt+G"), &os, &SAVED).unwrap();
        assert!(current.status().enabled && current.status().problem.is_some());
        current.set(on("Ctrl+Alt+K"), &os, &SAVED).unwrap();
        assert_eq!(os.ours(), ["Ctrl+Alt+K"]);
        assert!(current.status().problem.is_none());
        // 기본값도 여전히 막혀 있으면 지금 것을 지킵니다
        current.set(on(DEFAULT_KEYS), &os, &SAVED).unwrap_err();
        assert_eq!(os.ours(), ["Ctrl+Alt+K"]);
    }

    #[test]
    fn unsaved_change_is_undone() {
        let os = Fake::default();
        let mut current = started(None, &os);
        current.set(on("Ctrl+Alt+K"), &os, &DISK_FULL).unwrap_err();
        current.set(off(), &os, &DISK_FULL).unwrap_err();
        assert_eq!(os.ours(), ["Ctrl+Alt+G"]);
        assert_eq!(current.saved, Saved::default());
    }

    #[test]
    fn stuck_release_is_undone() {
        let os = Fake::default();
        let mut current = started(None, &os);
        os.stuck.set(true);
        current.set(off(), &os, &SAVED).unwrap_err();
        assert!(current.status().enabled && current.status().active);
        current.set(on("Ctrl+Alt+K"), &os, &SAVED).unwrap_err();
        assert_eq!(current.saved, Saved::default());
    }

    #[test]
    fn unreadable_setting_takes_nothing() {
        let os = Fake::default();
        let mut current = Current::default();
        current.start(Err("broken".to_owned()), &os);
        assert!(os.ours().is_empty());
        assert!(current.status().problem.is_some());
    }

    #[test]
    fn combos() {
        for good in ["Ctrl+Alt+G", "Ctrl+Shift+1", "Alt+Shift+F11", "Ctrl+Alt+Shift+Z"] {
            assert_eq!(normalize(good).unwrap(), good);
            assert!(good.parse::<Shortcut>().is_ok(), "{good}");
        }
        for bad in [
            "", "G", "Ctrl+G", "Alt+F4", "Ctrl+Alt", "Ctrl+Alt+F12", "Ctrl+Alt+F01", "Ctrl+Alt+g",
            "Ctrl+Ctrl+G", "Super+Alt+G", "Ctrl+Alt+Delete", "Ctrl+Alt+G+H", "Ctrl+Alt+Escape",
        ] {
            assert!(normalize(bad).is_err(), "{bad}");
        }
    }
}
