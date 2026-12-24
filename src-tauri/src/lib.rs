#[cfg(windows)]
mod autostart;
mod backup;
mod desktop;
mod ics;
mod migrate;
mod packaged;
mod storage;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    AppHandle, Emitter, Manager, WebviewWindow, WindowEvent,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt as AutostartExt};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tauri_plugin_updater::UpdaterExt;
use tauri_plugin_window_state::{AppHandleExt as WindowStateExt, StateFlags};

/// 시작 직후 한 번, 그 뒤로는 이 간격마다 새 버전을 확인합니다.
/// 위젯은 며칠씩 켜져 있으므로 시작 시 한 번만으로는 부족합니다.
const UPDATE_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

/// 어디서든 할 일을 적을 수 있게 하는 전역 단축키.
/// 위젯을 클릭하러 가야 한다면 "나중에 적어야지"로 새는 항목이 생깁니다.
const QUICK_ADD: &str = "Ctrl+Alt+G";

struct WidgetState {
    /// 트레이의 '항상 위에 표시'. 켜져 있으면 자리 유지를 하지 않습니다.
    pinned: AtomicBool,
    /// 사용자가 트레이에서 직접 숨겼는지.
    hidden: AtomicBool,
}

/// Win+D 순간 Progman이 솟아오르는 것을 사람 눈에 띄기 전에 따라잡는 간격.
const PARK_INTERVAL: Duration = Duration::from_millis(80);

/// 옮긴 자리를 적어 두는 주기. 끌고 있는 동안은 쓰지 않고 손을 뗀 뒤에 씁니다.
const SAVE_INTERVAL: Duration = Duration::from_secs(2);

#[cfg(windows)]
fn raw_handle(window: &WebviewWindow) -> Option<isize> {
    window.hwnd().ok().map(|h| h.0 as isize)
}

/// 위젯을 '바탕화면 바로 위'에 세워 둡니다.
///
/// alwaysOnBottom을 쓰지 않는 이유는 그것이 바탕화면보다도 아래로 보내기
/// 때문입니다. 대신 포커스가 없을 때마다 이 자리로 되돌려 놓으면, 다른 앱
/// 창보다는 항상 아래에 있으면서 Win+D로 바탕화면이 올라와도 가려지지
/// 않습니다. 조작하려고 클릭하면 Windows가 창을 올려 주고, 다른 곳을
/// 클릭해 포커스를 잃으면 다시 제자리로 내려갑니다.
#[cfg(windows)]
fn spawn_desktop_parker(app: &AppHandle, state: Arc<WidgetState>) {
    let handle = app.clone();

    std::thread::spawn(move || loop {
        std::thread::sleep(PARK_INTERVAL);

        if state.pinned.load(Ordering::Relaxed)
            || state.hidden.load(Ordering::Relaxed)
        {
            continue;
        }

        let Some(window) = handle.get_webview_window("main") else {
            continue;
        };
        let Some(hwnd) = raw_handle(&window) else {
            continue;
        };

        // 조작 중에는 아래로 내리지 않습니다.
        //
        // Focused 이벤트로 판단하지 않습니다. 그 이벤트는 창이 아니라 웹뷰의
        // 포커스에서 나옵니다. 다른 창을 쓰는 중에 위젯이 켜지면 창은 앞에
        // 오지 않았는데 '얻었다'만 오고 '잃었다'는 오지 않습니다. 그대로 믿으면
        // 한 번 클릭할 때까지 자리를 지키지 않아 Win+D에 가려집니다.
        if desktop::is_foreground(hwnd) {
            continue;
        }

        // 이미 제자리면 아무것도 하지 않습니다. 매번 SetWindowPos를 부르면
        // 다른 창의 z-order 변경과 불필요하게 다투게 됩니다.
        if desktop::is_parked(hwnd) {
            continue;
        }

        let inner = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            if let Some(window) = inner.get_webview_window("main") {
                if let Some(hwnd) = raw_handle(&window) {
                    desktop::park_above_desktop(hwnd);
                }
            }
        });
    });
}

/// macOS에서는 자리를 지키러 다닐 필요가 없습니다.
///
/// 창 레벨 -1이 이미 '모든 앱 창보다 아래, 배경화면보다는 위'이고, 아무도
/// 우리를 거기서 밀어내지 않습니다. Win+D에 해당하는 '데스크탑 보기'도
/// z-order가 아니라 창에 붙는 성질 하나로 막습니다(desktop/macos.rs).
/// 그래서 여기서는 한 번 세워 두기만 합니다.
///
/// 이름을 Windows 쪽과 맞춘 것은 부르는 자리를 하나로 두기 위해서입니다.
/// 두 경로가 같은 줄에서 갈라져야 나란히 읽힙니다.
#[cfg(target_os = "macos")]
fn spawn_desktop_parker(app: &AppHandle, _state: Arc<WidgetState>) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    // setup()은 메인 스레드에서 돕니다. AppKit을 만지려면 그래야 합니다.
    desktop::exempt_from_expose(&window);
    desktop::park(&window, false);
}

#[cfg(not(any(windows, target_os = "macos")))]
fn spawn_desktop_parker(_app: &AppHandle, _state: Arc<WidgetState>) {}

/// 옮겨 놓은 자리를 그때그때 적어 둡니다.
///
/// 플러그인은 앱이 정상적으로 끝날 때 저장합니다. 그런데 위젯이 꺼지는 방식에
/// 정상 종료만 있는 것이 아닙니다 — 업데이트 재시작, 작업 관리자에서 끝내기,
/// 로그오프, 정전. 그때마다 자리를 잊으면 사용자는 위젯을 매번 제자리로 다시
/// 끌어다 놓아야 하고, 그건 위젯을 두는 이유 자체를 갉아먹습니다.
///
/// 끌고 있는 동안 Moved가 수십 번 오므로 그때마다 파일을 쓰지는 않습니다.
/// 옮겨졌다는 표시만 남기고 여기서 몰아 씁니다.
fn spawn_position_saver(app: &AppHandle, moved: Arc<AtomicBool>) {
    let handle = app.clone();

    std::thread::spawn(move || loop {
        std::thread::sleep(SAVE_INTERVAL);

        if WINDOW_WIDENED.load(Ordering::Relaxed) || !moved.swap(false, Ordering::Relaxed) {
            continue;
        }

        save_position(&handle);
    });
}

/// 창 위치를 적어 둡니다. **반드시 메인 스레드에서.**
///
/// 플러그인은 상태 캐시를 잠근 채로 창에게 위치를 묻습니다. 그런데 그 물음은
/// 메인 스레드의 이벤트 루프를 거쳐야 답이 옵니다. 다른 스레드에서 부르면
/// '캐시를 쥔 채 메인 스레드를 기다리는' 모양이 되는데, 하필 그때 메인
/// 스레드가 창 이동 이벤트를 처리하며 같은 캐시를 잠그려 하면 둘이 서로를
/// 영원히 기다립니다. 창을 옮기는 순간 걸리는 덫입니다.
///
/// 그리고 메인 스레드가 멈추면 프런트에서 부른 명령이 하나도 돌아오지 않습니다.
/// 화면은 웹뷰가 따로 그리니 멀쩡해 보이는데, 적은 할 일이 디스크에 닿지
/// 못합니다 — 보이는데 저장되지 않는, 가장 나쁜 종류의 고장입니다.
///
/// 메인 스레드에서 부르면 잠금과 물음이 같은 스레드에서 차례로 일어나 기다릴
/// 일이 없습니다. 바탕화면에 창을 붙여 두는 쪽도 같은 이유로 이렇게 합니다.
fn save_position(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Err(err) = handle.save_window_state(StateFlags::POSITION) {
            log::warn!("창 위치를 저장하지 못했습니다: {err}");
        }
    });
}

/// 창은 숨은 채로 뜨고, 프런트가 내용에 맞춰 크기를 잡은 뒤 스스로 보여 줍니다.
///
/// 그런데 프런트가 그 전에 죽으면 창이 영영 안 보입니다. 트레이 메뉴로 꺼낼
/// 수는 있지만, 그걸 알아내야 하는 건 사용자 사정이 아닙니다. 그래서 시간이
/// 지나도 여전히 숨어 있으면 여기서 대신 보여 줍니다 — 잘려 보이는 편이
/// 안 보이는 것보다 낫습니다.
fn spawn_reveal_fallback(app: &AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(2500));
        let inner = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            if let Some(window) = inner.get_webview_window("main") {
                if !window.is_visible().unwrap_or(true) {
                    log::warn!("프런트가 창을 띄우지 못해 대신 보여 줍니다");
                    let _ = window.show();
                }
            }
        });
    });
}

/// 새 버전 확인은 30초 안에 답이 없으면 그만둡니다. 내려받기에는 걸리지 않습니다.
fn updater(app: &AppHandle) -> tauri_plugin_updater::Result<tauri_plugin_updater::Updater> {
    app.updater_builder().timeout(Duration::from_secs(30)).build()
}

/// 새 버전이 있으면 트레이 메뉴에 알립니다.
///
/// 찾자마자 받아서 설치하지는 않습니다. 설치는 앱 재시작을 뜻하는데, 할 일을
/// 적는 중에 창이 사라지면 그건 데이터를 잃는 것과 같습니다. 언제 설치할지는
/// 사용자가 정합니다.
async fn look_for_update(app: &AppHandle) {
    let updater = match updater(app) {
        Ok(u) => u,
        Err(err) => {
            log::warn!("업데이터를 쓸 수 없습니다: {err}");
            return;
        }
    };

    match updater.check().await {
        Ok(Some(update)) => {
            if let Some(tray) = app.tray_by_id("main-tray") {
                let _ = tray.set_tooltip(Some(format!("GravityDue — 새 버전 v{} 사용 가능", update.version)));
            }
            // 위젯이 직접 알립니다. 트레이 메뉴는 열어 봐야 보이는데, 열어 볼
            // 이유를 모르는 사람에게는 없는 것과 같습니다.
            let _ = app.emit("gravitydue://update-available", update.version.clone());
            log::info!("새 버전 v{} 발견", update.version);
        }
        Ok(None) => {}
        Err(err) => {
            // 네트워크가 끊겨 있거나 릴리스가 아직 없으면 여기로 옵니다.
            // 위젯 본연의 기능과 무관하므로 조용히 넘어갑니다.
            log::info!("업데이트 확인 실패(무시): {err}");
        }
    }
}

/// 새 버전이 있으면 버전 문자열을, 없으면 None을 돌려줍니다.
///
/// 설정 화면이 트레이와 같은 코드를 씁니다. 확인과 설치가 두 벌이 되면 어느
/// 쪽이 무엇을 봤는지 어긋나는 순간 원인을 찾을 수 없게 됩니다.
#[tauri::command]
async fn check_update(app: AppHandle) -> Result<Option<String>, String> {
    if packaged::is_packaged() {
        return Ok(None); // 스토어가 업데이트합니다
    }
    let updater = updater(&app).map_err(|e| e.to_string())?;
    match updater.check().await {
        Ok(Some(update)) => Ok(Some(update.version)),
        Ok(None) => Ok(None),
        Err(err) => Err(err.to_string()),
    }
}

/// 받아서 설치하고 다시 시작합니다.
///
/// 진행률을 이벤트로 흘려보냅니다. 수십 MB를 받는 동안 화면이 멈춰 있으면
/// 사용자는 고장과 구분할 수 없습니다.
#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    if packaged::is_packaged() {
        return Err("Microsoft Store에서 업데이트합니다".into());
    }
    let updater = updater(&app).map_err(|e| e.to_string())?;
    let update = updater
        .check()
        .await
        .map_err(|e| {
            log::error!("업데이트 확인 실패: {e}");
            e.to_string()
        })?
        .ok_or_else(|| "이미 최신 버전입니다".to_string())?;

    let mut got: u64 = 0;
    let progress = app.clone();
    let done = app.clone();

    update
        .download_and_install(
            move |chunk, total| {
                got += chunk as u64;
                let pct = total.map(|t| (got as f64 / t as f64 * 100.0).round() as u32);
                let _ = progress.emit("gravitydue://update-progress", pct);
            },
            move || {
                let _ = done.emit("gravitydue://update-progress", 100u32);
            },
        )
        .await
        // 설치는 남의 컴퓨터에서 일어납니다. 여기서 남기지 않으면 무엇이
        // 잘못됐는지 알아낼 방법이 화면을 읽어 전해 주는 것뿐이고, 그 화면이
        // 아무 말도 안 하면 통로가 아예 없습니다. 배포판이 경고 이상만
        // 남기므로 error로 적습니다.
        .map_err(|e| {
            log::error!("업데이트 설치 실패: {e}");
            e.to_string()
        })?;

    // 재시작 직전에 자리를 직접 적어 둡니다. restart()는 정상 종료 경로를 타지
    // 않아서, 플러그인이 저장할 기회를 얻지 못한 채 프로세스가 갈아치워집니다.
    // 업데이트 한 번에 위젯이 낯선 자리에 가 있는 이유가 이것입니다.
    //
    // 저장과 재시작을 한 덩어리로 메인 스레드에 맡깁니다. 이 명령은 비동기라
    // 메인 스레드가 아닌 곳에서 도는데, 거기서 저장을 부르면 멈춥니다
    // (save_position의 설명 참고). 그리고 순서가 지켜져야 합니다 — 저장을
    // 맡겨만 두고 여기서 재시작하면 적히기 전에 프로세스가 사라집니다.
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Err(err) = handle.save_window_state(StateFlags::POSITION) {
            log::warn!("재시작 전 창 위치를 저장하지 못했습니다: {err}");
        }
        handle.restart();
    });

    Ok(())
}

/// Microsoft Store로 설치한 앱인지. 설정 화면이 업데이트 줄을 바꿔 그립니다.
#[tauri::command]
fn is_store_app() -> bool {
    packaged::is_packaged()
}

/// 스토어 버전의 알림. 설치본은 알림 플러그인을 그대로 씁니다(notify.ts).
#[tauri::command(async)]
fn notify_packaged(title: String, body: String) -> Result<(), String> {
    packaged::notify(&title, &body).inspect_err(|e| log::error!("알림을 보내지 못했습니다: {e}"))
}

// 스토어 버전은 Windows의 답을 기다려야 하므로 메인 스레드 밖에서 돕니다.
#[tauri::command(async)]
fn autostart_enabled(app: AppHandle) -> bool {
    if packaged::is_packaged() {
        return packaged::autostart_enabled().unwrap_or_else(|err| {
            log::warn!("자동 시작 상태를 읽지 못했습니다: {err}");
            false
        });
    }
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command(async)]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    if packaged::is_packaged() {
        return packaged::set_autostart(enabled);
    }
    // 못 만들어도 멈추지 않습니다. 이어지는 enable이 실패한 이유를 돌려줍니다.
    #[cfg(windows)]
    if enabled {
        if let Err(err) = autostart::ensure_run_key() {
            log::warn!("Run 키를 만들지 못했습니다: {err}");
        }
    }
    let launcher = app.autolaunch();
    let result = if enabled { launcher.enable() } else { launcher.disable() };
    result.map_err(|e| e.to_string())
}

/// 할 일과 설정을 읽고 씁니다(persist.ts). 디스크를 기다리므로 메인 스레드
/// 밖에서 돕니다.
#[tauri::command(async)]
fn storage_get(
    storage: tauri::State<'_, storage::Storage>,
    file: String,
    key: String,
) -> Result<Option<serde_json::Value>, String> {
    storage.get(&file, &key)
}

#[tauri::command(async)]
fn storage_set(
    storage: tauri::State<'_, storage::Storage>,
    file: String,
    key: String,
    value: serde_json::Value,
) -> Result<(), String> {
    storage.put(&file, &key, Some(value))
}

#[tauri::command(async)]
fn storage_delete(
    storage: tauri::State<'_, storage::Storage>,
    file: String,
    key: String,
) -> Result<(), String> {
    storage.put(&file, &key, None)
}

/// 켤 때 깨진 파일이 있었으면 어떻게 했는지. 화면이 사용자에게 알립니다.
#[tauri::command]
fn storage_recovery(storage: tauri::State<'_, storage::Storage>) -> Option<storage::Recovery> {
    let found = storage.recovered();
    found
        .iter()
        .find(|(_, how)| *how == storage::Recovery::Lost)
        .or(found.first())
        .map(|(_, how)| *how)
}

/// 구독한 캘린더를 읽어 회차 목록으로 돌려줍니다.
///
/// 지난 것을 얼마나 남길지는 프런트가 정합니다. 무한정 펴면 매주 있는 수업이
/// 학기 내내 쌓이고, 아예 안 남기면 어제 놓친 것이 조용히 사라집니다.
#[tauri::command]
async fn fetch_calendar(
    handle: String,
    back_days: i64,
    ahead_days: i64,
) -> Result<Vec<ics::Occurrence>, String> {
    // 주소는 여기서만 꺼냅니다. 프런트는 손잡이만 들고 있습니다.
    let url = ics::read_url(&handle)?;
    let text = ics::fetch(&url).await.map_err(ics::Failure::message)?;
    expand_calendar(text, back_days, ahead_days).await
}

/// 새 캘린더를 연결합니다. 받아 온 뒤에만 주소를 저장소에 넣습니다.
#[tauri::command]
async fn connect_calendar(
    handle: String,
    url: String,
    back_days: i64,
    ahead_days: i64,
) -> Result<Vec<ics::Occurrence>, ics::Failure> {
    let text = ics::connect(&url, |url| ics::save_url(&handle, url)).await?;
    expand_calendar(text, back_days, ahead_days)
        .await
        .map_err(ics::Failure::Temporary)
}

async fn expand_calendar(
    text: String,
    back_days: i64,
    ahead_days: i64,
) -> Result<Vec<ics::Occurrence>, String> {
    // 일정이 수천 건이면 펴는 데 시간이 걸립니다. 다른 명령을 막지 않게 따로 돕니다.
    tauri::async_runtime::spawn_blocking(move || {
        let now = chrono::Utc::now();
        ics::expand(
            &text,
            now - chrono::Duration::days(back_days.clamp(0, 365)),
            now + chrono::Duration::days(ahead_days.clamp(1, 730)),
        )
    })
    .await
    .map_err(|e| e.to_string())
}

/// 예전 판이 목록에 적어 둔 주소를 자격 증명 저장소로 옮길 때 씁니다.
#[tauri::command]
fn save_calendar_url(handle: String, url: String) -> Result<(), String> {
    ics::save_url(&handle, &url)
}

#[tauri::command]
fn forget_calendar_url(handle: String) -> Result<(), String> {
    ics::forget_url(&handle)
}

/// 내보낸 할 일을 다운로드 폴더에 적고 파일 이름을 돌려줍니다.
///
/// 저장할 자리를 묻지 않습니다. 묻는 창을 띄우려면 플러그인이 하나 더 필요한데,
/// 다운로드 폴더면 어디 있는지 누구나 압니다.
#[tauri::command(async)]
fn export_backup(app: AppHandle, text: String) -> Result<String, String> {
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    let stem = format!("GravityDue-{}", chrono::Local::now().format("%Y-%m-%d"));
    let path = backup::write_new(&dir, &stem, &text)?;
    Ok(path.file_name().unwrap_or_default().to_string_lossy().into_owned())
}

/// 가져오기 직전의 모습을 앱 데이터 폴더의 backups에 남깁니다.
#[tauri::command(async)]
fn keep_before_import(app: AppHandle, text: String) -> Result<String, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("backups");
    let stem = format!("before-import-{}", chrono::Local::now().format("%Y-%m-%d"));
    let path = backup::write_new(&dir, &stem, &text)?;
    Ok(path.to_string_lossy().into_owned())
}

/// 왼쪽 가장자리를 끄는 동안 창은 화면 밖까지 넓혀져 있습니다. 그때의 위치는
/// 위젯의 자리가 아니므로 저장하지 않습니다.
static WINDOW_WIDENED: AtomicBool = AtomicBool::new(false);

/// 창을 옮기면서 크기를 바꿉니다. 왼쪽 가장자리 끌기가 씁니다(App.svelte의 openLeft).
///
/// async가 아니라서 메인 스레드에서 돕니다. 창을 만지려면 그래야 합니다.
#[tauri::command]
fn shift_window(
    window: WebviewWindow,
    dx: i32,
    width: i32,
    height: i32,
    widened: bool,
) -> Result<(), String> {
    #[cfg(windows)]
    {
        let hwnd = raw_handle(&window).ok_or("창을 찾지 못했습니다")?;
        WINDOW_WIDENED.store(widened, Ordering::Relaxed);
        if desktop::shift_window(hwnd, dx, width, height) {
            Ok(())
        } else {
            Err("창을 옮기지 못했습니다".into())
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (window, dx, width, height, widened);
        Err("이 플랫폼에서는 왼쪽 가장자리를 끌 수 없습니다".into())
    }
}

/// 위젯은 다른 창 뒤에 깔리고 작업표시줄에도 뜨지 않습니다. 되찾을 수단이
/// 없으면 사용자 입장에서는 앱이 사라진 것과 구분되지 않습니다.
fn build_tray(app: &tauri::App, state: Arc<WidgetState>) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "위젯 표시", true, None::<&str>)?;
    let hide = MenuItem::with_id(app, "hide", "위젯 숨기기", true, None::<&str>)?;
    let pin = CheckMenuItem::with_id(app, "pin", "항상 위에 표시", true, false, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "종료", true, None::<&str>)?;

    // 자동 시작과 업데이트는 설정 화면에만 둡니다. 양쪽에 두면 한쪽을 바꿀
    // 때마다 다른 쪽 표시를 맞춰야 하고, 그 동기화가 어긋나는 순간 표시와 실제가
    // 달라집니다. 한 곳에만 있으면 어긋날 자리가 없습니다.
    let menu = Menu::with_items(app, &[&show, &hide, &pin, &sep, &quit])?;
    let pin_ref = pin.clone();

    // 시작 직후 한 번, 이후 주기적으로 확인합니다. 스토어 버전은 스토어가
    // 업데이트하므로 묻지 않습니다.
    if !packaged::is_packaged() {
        let handle = app.handle().clone();
        std::thread::spawn(move || loop {
            let app = handle.clone();
            tauri::async_runtime::spawn(async move { look_for_update(&app).await });
            std::thread::sleep(UPDATE_INTERVAL);
        });
    }

    let tray = TrayIconBuilder::with_id("main-tray");

    // macOS 메뉴 막대는 단색 템플릿 이미지를 기대합니다.
    //
    // 컬러 아이콘을 넣으면 시스템 아이콘들 사이에서 혼자 튀고, 메뉴 막대가
    // 밝은 배경일 때 어두운 아이콘이 그대로 남아 안 보입니다. 템플릿으로
    // 넘기면 macOS가 배경에 맞춰 알아서 뒤집습니다.
    //
    // Windows 트레이에는 그 개념이 없고, 단색 검정 아이콘을 넣으면 어두운
    // 작업표시줄에서 사라집니다. 그래서 갈라 씁니다.
    #[cfg(target_os = "macos")]
    let tray = tray
        .icon(tauri::image::Image::from_bytes(include_bytes!(
            "../icons/tray-template.png"
        ))?)
        .icon_as_template(true);

    #[cfg(not(target_os = "macos"))]
    let tray = tray.icon(app.default_window_icon().unwrap().clone());

    tray.tooltip("GravityDue")
        .menu(&menu)
        .on_menu_event(move |app, event| {
            let Some(window) = app.get_webview_window("main") else {
                return;
            };

            match event.id.as_ref() {
                "show" => {
                    state.hidden.store(false, Ordering::Relaxed);
                    let _ = window.show();
                    let _ = window.set_focus();
                }
                "hide" => {
                    state.hidden.store(true, Ordering::Relaxed);
                    let _ = window.hide();
                }
                "pin" => {
                    // 체크 항목은 클릭 시점에 이미 토글되어 있습니다.
                    let pinned = pin_ref.is_checked().unwrap_or(false);
                    state.pinned.store(pinned, Ordering::Relaxed);
                    let _ = window.set_always_on_top(pinned);
                    if pinned {
                        let _ = window.set_focus();
                    }
                    // macOS에서 set_always_on_top(false)는 창을 '보통' 레벨로
                    // 되돌립니다. 그대로 두면 고정을 풀 때마다 위젯이 다른 앱
                    // 창과 같은 층에 남아 앞을 가로막습니다. Windows에서는
                    // 폴링이 다음 순번에 알아서 처리하는 자리입니다.
                    #[cfg(target_os = "macos")]
                    if !pinned {
                        desktop::park(&window, false);
                    }
                }
                "quit" => app.exit(0),
                _ => {}
            }
        })
        .build(app)?;

    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let context = tauri::generate_context!();
    if let Err(err) = migrate::run(&context.config().identifier) {
        migrate::explain(&err);
        return;
    }

    let builder = tauri::Builder::default();

    // 두 번 뜨지 않게 합니다.
    //
    // macOS는 OS가 알아서 막습니다 — 이미 도는 앱을 다시 열면 새 프로세스가
    // 아니라 Reopen 신호가 오고, 그건 아래 run 콜백이 받습니다. Windows에는
    // 그런 것이 없어서 바로가기를 누를 때마다 프로세스가 하나씩 늘어납니다.
    //
    // 보기 흉한 정도가 아니라 데이터를 잃는 문제입니다. 두 프로세스가 같은
    // 파일에 할 일을 쓰는데 서로의 존재를 모릅니다. 한쪽이 읽은 뒤 다른 쪽이
    // 쓰고, 먼저 읽은 쪽이 나중에 쓰면 그 사이에 적은 것이 사라집니다.
    //
    // 이 플러그인은 가장 먼저 걸어야 합니다.
    #[cfg(windows)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
        // 새로 뜨는 대신 이미 있는 위젯을 꺼냅니다. macOS의 Reopen과 같은
        // 동작이라, 두 플랫폼에서 '다시 실행'이 같은 뜻이 됩니다.
        if let Some(state) = app.try_state::<Arc<WidgetState>>() {
            state.hidden.store(false, Ordering::Relaxed);
        }
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.show();
            let _ = window.set_focus();
        }
    }));

    // 스토어 버전에는 업데이터를 아예 붙이지 않습니다. 붙여만 두고 안 쓰면
    // 언젠가 누가 부르는 순간 읽기 전용 패키지 폴더에 설치 파일을 돌리게 됩니다.
    let builder = if packaged::is_packaged() {
        builder
    } else {
        builder.plugin(tauri_plugin_updater::Builder::new().build())
    };

    builder
        // 창 위치를 기억합니다. 크기는 내용에 맞춰 우리가 직접 정하므로
        // POSITION만 저장합니다. SIZE까지 맡기면 복원된 크기와 우리가 계산한
        // 크기가 매번 다퉈 창이 들썩입니다.
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(tauri_plugin_window_state::StateFlags::POSITION)
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        // 할 일과 주제를 앱 데이터 폴더의 JSON 파일에 둡니다. localStorage는
        // 브라우저가 언제든 비울 수 있고 출처에 묶여 있어 사용자 데이터를
        // 맡기기에 적절하지 않습니다.
        //
        // setup이 아니라 플러그인으로 거는 이유는 순서입니다. 창은 setup보다
        // 먼저 만들어지므로, 화면이 읽기 전에 파일을 확인하려면 여기여야 합니다.
        .plugin(
            tauri::plugin::Builder::<tauri::Wry>::new("storage")
                .setup(|app, _| {
                    app.manage(storage::Storage::open(app.path().app_data_dir()?));
                    Ok(())
                })
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    // 누르는 순간에만 반응합니다. 떼는 것까지 받으면 두 번 열립니다.
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    if let Some(state) = app.try_state::<Arc<WidgetState>>() {
                        state.hidden.store(false, Ordering::Relaxed);
                    }
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                        // 창을 띄우는 것만으로는 부족합니다. 입력칸에 커서까지
                        // 가 있어야 바로 타이핑할 수 있습니다.
                        let _ = window.emit("gravitydue://focus-input", ());
                    }
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            check_update,
            install_update,
            is_store_app,
            notify_packaged,
            autostart_enabled,
            set_autostart,
            fetch_calendar,
            connect_calendar,
            save_calendar_url,
            forget_calendar_url,
            shift_window,
            storage_get,
            storage_set,
            storage_delete,
            storage_recovery,
            export_backup,
            keep_before_import
        ])
        .setup(|app| {
            // 배포판에서도 남깁니다.
            //
            // 저장이 조용히 실패하는 일을 한 번 겪고 나니, 로그가 없으면
            // 사용자 PC에서 무슨 일이 있었는지 알아낼 방법이 없다는 것이
            // 분명해졌습니다. 배포판은 경고 이상만 남겨 파일이 불어나지
            // 않게 합니다.
            // 배포판도 Info까지 남깁니다. Warn만 남기던 동안, 화면과 파일이
            // 갈라진 세션이 로그에 아무 흔적도 남기지 않아 원인을 찾는 데
            // 하루가 걸렸습니다. 한 달치가 4KB라 비용도 거의 없습니다.
            let level = log::LevelFilter::Info;
            app.handle()
                .plugin(tauri_plugin_log::Builder::default().level(level).build())?;

            // 파일 확인은 로그보다 먼저 끝나 있습니다. 결과만 여기서 남깁니다.
            for (file, how) in app.state::<storage::Storage>().recovered() {
                log::error!("{file} 파일이 손상되어 있었습니다: {how:?}");
            }

            // 캘린더 주소를 둘 파일의 자리를 알려 줍니다.
            //
            // macOS에서만 씁니다. 키체인이 앱을 코드 서명으로 식별하는데 우리는
            // ad-hoc 서명이라 업데이트할 때마다 낯선 앱이 되고, 그때마다 로그인
            // 암호를 묻습니다. Windows 자격 증명 저장소에는 그 문제가 없어서
            // 그대로 둡니다. 자세한 사정은 ics.rs 머리말에 있습니다.
            #[cfg(target_os = "macos")]
            match app.path().app_data_dir() {
                Ok(dir) => ics::set_data_dir(dir),
                Err(err) => log::error!("앱 데이터 폴더를 찾지 못했습니다: {err}"),
            }

            // Dock에 아이콘을 두지 않습니다. skipTaskbar의 macOS 짝입니다.
            //
            // Info.plist의 LSUIElement가 같은 일을 하고, 그쪽이 더 낫습니다 —
            // 실행 순간부터 적용되어 아이콘이 떴다 사라지는 깜빡임이 없습니다.
            // 그런데 그 값이 번들에 실제로 박혔는지는 앱이 켜져 봐야 알 수
            // 있고, 안 박혔을 때 사용자가 보는 것은 '작업표시줄에 뜨지
            // 않는다'는 약속이 깨진 위젯입니다. 위젯은 트레이로 되찾는
            // 물건이라 Dock에 있으면 되찾는 길이 두 개가 되고, 그중 하나는
            // 우리가 관리하지 않는 길입니다.
            //
            // 그래서 여기서 한 번 더 못 박습니다. plist가 제대로 들어갔다면
            // 이 호출은 이미 accessory인 상태를 다시 지정하는 것이라 아무
            // 일도 하지 않습니다. 들어가지 않았다면 이 줄이 마지막 방어선입니다.
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let state = Arc::new(WidgetState {
                pinned: AtomicBool::new(false),
                hidden: AtomicBool::new(false),
            });

            // 이벤트 루프에서도 상태에 닿아야 합니다. 앱을 다시 실행해 위젯을
            // 꺼내는 경로(아래 Reopen)가 '숨김'을 풀어야 하는데, 그 처리는
            // setup이 끝난 뒤에 도는 자리라 여기서 넘겨 두는 수밖에 없습니다.
            app.manage(state.clone());

            build_tray(app, state.clone())?;

            if let Some(window) = app.get_webview_window("main") {
                #[cfg(target_os = "macos")]
                let focus_state = state.clone();
                let moved = Arc::new(AtomicBool::new(false));
                let dirty = moved.clone();
                #[cfg(target_os = "macos")]
                let park_window = window.clone();

                window.on_window_event(move |event| match event {
                    // macOS에는 자리를 되찾아 주는 폴링이 없습니다. 여기가
                    // 유일한 왕복 지점입니다 — 클릭하면 올라오고, 포커스를
                    // 잃으면 내려갑니다. 고정 중에는 건드리지 않습니다.
                    // 그게 고정의 뜻입니다.
                    #[cfg(target_os = "macos")]
                    WindowEvent::Focused(focused) => {
                        if !focus_state.pinned.load(Ordering::Relaxed) {
                            desktop::park(&park_window, *focused);
                        }
                    }
                    WindowEvent::Moved(_) => dirty.store(true, Ordering::Relaxed),
                    _ => {}
                });

                spawn_position_saver(app.handle(), moved);
            }

            spawn_desktop_parker(app.handle(), state);
            spawn_reveal_fallback(app.handle());

            if let Ok(shortcut) = QUICK_ADD.parse::<Shortcut>() {
                if let Err(err) = app.global_shortcut().register(shortcut) {
                    // 다른 앱이 이미 쓰고 있으면 등록에 실패합니다. 그래도
                    // 위젯 자체는 멀쩡히 동작해야 하므로 경고만 남깁니다.
                    log::warn!("전역 단축키 {QUICK_ADD} 등록 실패: {err}");
                }
            }

            Ok(())
        })
        .build(context)
        .expect("error while running tauri application")
        .run(|_handle, _event| {
            // 트레이 아이콘을 잃었을 때 위젯을 되찾는 길.
            //
            // macOS 메뉴 막대는 자리가 모자라면 아이콘을 말없이 숨깁니다.
            // 노치가 있는 맥북에서 항목이 많으면 그 뒤로 밀려 아예 보이지
            // 않습니다. Windows 트레이처럼 넘친 것을 모아 주는 버튼이 없어서,
            // 위젯을 되찾는 유일한 손잡이가 소리 없이 사라질 수 있습니다.
            //
            // 그때 사람이 실제로 하는 행동은 정해져 있습니다 — 앱을 다시
            // 실행합니다. macOS는 이미 도는 앱을 두 번 띄우지 않고 대신 이
            // 이벤트를 보냅니다. 받지 않으면 아무 일도 일어나지 않고,
            // 사용자가 보기에 앱은 고장 난 것입니다.
            //
            // 단축키를 메뉴에 적어 두는 방법도 생각했지만 그건 답이 아닙니다.
            // 메뉴를 열 수 있어야 읽을 수 있는데, 문제는 메뉴를 못 여는
            // 상황입니다.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                if let Some(state) = _handle.try_state::<Arc<WidgetState>>() {
                    state.hidden.store(false, Ordering::Relaxed);
                }
                if let Some(window) = _handle.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        });
}
