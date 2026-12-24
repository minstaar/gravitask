//! 구독한 캘린더에서 마감을 읽어 옵니다.
//!
//! 프런트가 아니라 여기서 가져오는 이유가 둘입니다. 첫째, 웹뷰의 CSP가
//! `default-src 'self'`라 바깥으로 요청을 못 보냅니다. 둘째, 비공개 캘린더
//! 주소는 사실상 비밀번호라 웹뷰에 두지 않는 편이 낫습니다.
//!
//! 반복 규칙(RRULE)은 직접 풀지 않습니다. 요일과 간격과 횟수에 타임존까지
//! 얽히면 직접 짠 코드가 조용히 틀리기 시작하는데, 조용히 틀린 마감 알림은
//! 없느니만 못합니다.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

use chrono::{DateTime, Duration, NaiveDate, NaiveDateTime, TimeZone, Utc};
use rrule::{RRule, Tz, Unvalidated};
use serde::Serialize;

/// 한 회차. 프런트의 Task 하나가 됩니다.
#[derive(Debug, Clone, Serialize)]
pub struct Occurrence {
    /// 반복 계열 전체를 가리키는 값. 회차 구분에는 쓸 수 없습니다.
    pub uid: String,
    /// 이 회차를 가리키는 값. 완료 표시를 여기에 겁니다.
    ///
    /// UID만으로 표시하면 이번 주 수업을 체크하는 순간 학기 전체가 완료
    /// 처리됩니다. UID와 회차 시작 시각을 함께 씁니다.
    pub occurrence_key: String,
    pub title: String,
    /// 마감 시각 (epoch ms)
    pub due: i64,
    pub all_day: bool,
}

/// 종일 일정을 몇 시로 볼 것인가.
///
/// 규칙은 하나입니다 — **마감은 일정이 시작되는 순간이다. 다만 시작이 '날'
/// 단위로만 정해져 있으면 그날이 끝날 때까지가 여유다.**
///
/// 이 하나로 네 경우가 다 설명됩니다.
///  - 14:00 회의 → 14:00
///  - 8/21 종일 → 8/21 23:59 (하루가 통째로 남아 있는데 아침에 지난 일로
///    만들면 안 됩니다)
///  - 8/21~8/23 시험 기간 → 8/21 23:59 (준비가 끝나 있어야 하는 날은 시작일이고,
///    끝나는 날은 아무 행동도 요구하지 않습니다)
///  - 8/21~8/23 학회(시각 있음) → 8/21 시작 시각
///
/// 한때 며칠짜리를 마지막 날로 잡았는데, 그러면 시험 첫날에 위젯이 "아직 이틀
/// 남음"이라고 말합니다. 이미 시험 중인데도요.
const ALL_DAY_HOUR: u32 = 23;
const ALL_DAY_MIN: u32 = 59;

/// 반복 일정 하나가 앞으로 내놓을 수 있는 회차 수.
///
/// 일회성 마감은 넉 달 앞이라도 봐야 합니다 — 논문 마감이 그렇습니다. 그런데
/// 반복 일정에 같은 잣대를 대면 매주 있는 수업 하나가 열일곱 장이 됩니다.
/// 15주 뒤 수업은 지금 아무것도 바꾸지 않으므로 자리만 먹습니다.
///
/// 다음 것과 그다음 것까지만 둡니다. 하나만 두면 이번 것을 끝낸 순간 그 과목이
/// 화면에서 사라져 다음이 언제인지 알 수 없고, 둘이면 늘 하나는 남습니다.
const MAX_UPCOMING_PER_SERIES: usize = 2;

/// 캘린더 주소를 두는 곳.
/// 캘린더 주소를 어디에 두는가.
///
/// 비공개 ICS 주소는 사실상 비밀번호입니다 — 그 주소를 아는 사람은 캘린더
/// 전체를 읽습니다. 그래서 원래는 양쪽 다 OS 자격 증명 저장소에 넣었습니다.
///
/// macOS에서는 그 선택이 값을 요구했습니다. 키체인은 항목마다 어떤 앱이 읽어도
/// 되는지를 **코드 서명으로** 기억하는데, 우리는 ad-hoc 서명이라 빌드마다
/// 서명이 달라집니다. 업데이트한 앱은 macOS 눈에 남의 비밀을 달라는 낯선
/// 프로그램이고, 그래서 로그인 암호를 묻습니다. 클릭으로 넘길 수 있는 종류가
/// 아니라 Developer ID 인증서로만 풀립니다.
///
/// Windows 자격 증명 저장소에는 이 문제가 없습니다. 앱을 서명으로 식별하지
/// 않아서 다시 묻는 일이 없습니다.
///
/// 그래서 갈랐습니다 — 값을 치르지 않는 쪽은 그대로 두고, 치르는 쪽만 파일로
/// 내립니다. 플랫폼마다 다른 것이 어색해 보이지만 어색한 것은 상황이지 이
/// 선택이 아닙니다. 같은 값을 치르지 않는데 같은 선택을 할 이유가 없습니다.
///
/// **macOS에서 잃는 것을 분명히 적어 둡니다:** 같은 사용자로 도는 다른 앱이
/// 이 파일을 물어보지 않고 읽을 수 있습니다. `~/Library/Application Support`는
/// TCC 보호 밖입니다. 새는 것은 캘린더를 **읽는** 권한 하나이고 계정이나 쓰기
/// 권한은 아니지만, 키체인이 막아 주던 것을 내려놓은 것은 맞습니다.
///
/// 바뀌지 않는 것: 주소는 여기서만 꺼내 씁니다. 프런트로 돌려주지 않습니다 —
/// 웹뷰에 두지 않는 것이 애초에 Rust에서 가져오기로 한 이유의 절반이었습니다.
const KEYRING_SERVICE: &str = "gravitydue-calendar";

/// 이름을 바꾸기 전(Gravitask 1.0.x까지)에 등록한 주소가 있는 곳. 새 이름에 없을 때
/// 여기서 가져옵니다. 예전 항목은 연결을 해제할 때 함께 지웁니다.
const OLD_KEYRING_SERVICE: &str = "gravitask-calendar";

/// 한 번 꺼낸 주소는 이 프로세스가 사는 동안 들고 있습니다.
///
/// 캘린더를 20분마다 받아 오는데 주소는 그 사이에 바뀌지 않습니다. 저장소를
/// 그때마다 다시 여는 것은 전부 같은 답을 받으려고 여는 것입니다.
fn cache() -> &'static Mutex<HashMap<String, String>> {
    static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn save_url(handle: &str, url: &str) -> Result<(), String> {
    let url = url.trim();
    store::save(handle, url)?;
    // 저장이 성공한 뒤에만 캐시에 넣습니다. 실패한 값을 들고 있으면 다음
    // 받아오기가 저장되지도 않은 주소를 쓰게 됩니다.
    cache()
        .lock()
        .unwrap()
        .insert(handle.to_string(), url.to_string());
    Ok(())
}

pub fn read_url(handle: &str) -> Result<String, String> {
    if let Some(url) = cache().lock().unwrap().get(handle) {
        return Ok(url.clone());
    }
    let url = store::read(handle)?;
    cache()
        .lock()
        .unwrap()
        .insert(handle.to_string(), url.clone());
    Ok(url)
}

pub fn forget_url(handle: &str) -> Result<(), String> {
    // 캐시를 먼저 비웁니다. 저장소에서 지우는 데 실패하더라도 이 실행에서는
    // 더 쓰지 않는 것이 맞습니다 — 사용자는 지우라고 했습니다.
    cache().lock().unwrap().remove(handle);
    store::forget(handle)
}

#[cfg(windows)]
mod store {
    use super::{KEYRING_SERVICE, OLD_KEYRING_SERVICE};

    fn entry(service: &str, handle: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(service, handle)
            .map_err(|e| format!("자격 증명 저장소를 열지 못했습니다: {e}"))
    }

    pub fn save(handle: &str, url: &str) -> Result<(), String> {
        entry(KEYRING_SERVICE, handle)?
            .set_password(url)
            .map_err(|e| format!("주소를 저장하지 못했습니다: {e}"))
    }

    pub fn read(handle: &str) -> Result<String, String> {
        if let Ok(url) = entry(KEYRING_SERVICE, handle)?.get_password() {
            return Ok(url);
        }
        let url = entry(OLD_KEYRING_SERVICE, handle)?
            .get_password()
            .map_err(|_| "저장된 주소를 찾을 수 없습니다. 캘린더를 다시 연결해 주세요.".to_string())?;
        // 옮겨 적지 못해도 주소는 있으니 씁니다. 다음에 다시 옮깁니다.
        if let Err(err) = save(handle, &url) {
            log::warn!("{err}");
        }
        Ok(url)
    }

    pub fn forget(handle: &str) -> Result<(), String> {
        // 한쪽을 못 지워도 다른 쪽은 지웁니다. 하나라도 남으면 실패입니다.
        [OLD_KEYRING_SERVICE, KEYRING_SERVICE]
            .map(|service| entry(service, handle).and_then(|e| deleted(e.delete_credential())))
            .into_iter()
            .collect()
    }

    /// 원래 없던 것은 지운 것과 같고, 있는데 못 지운 것은 실패입니다.
    /// 둘을 섞으면 비공개 주소가 남았는데도 지웠다고 말하게 됩니다.
    pub(super) fn deleted(result: keyring::Result<()>) -> Result<(), String> {
        match result {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(format!("주소를 지우지 못했습니다: {e}")),
        }
    }
}

#[cfg(target_os = "macos")]
mod store {
    use std::collections::HashMap;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::sync::OnceLock;

    use super::OLD_KEYRING_SERVICE;

    static DATA_DIR: OnceLock<PathBuf> = OnceLock::new();

    /// 앱 데이터 폴더를 알려 줍니다. setup에서 한 번 부릅니다.
    pub fn set_data_dir(dir: PathBuf) {
        let _ = DATA_DIR.set(dir);
    }

    fn file() -> Result<PathBuf, String> {
        let dir = DATA_DIR
            .get()
            .ok_or_else(|| "앱 데이터 폴더를 아직 모릅니다".to_string())?;
        fs::create_dir_all(dir).map_err(|e| format!("폴더를 만들지 못했습니다: {e}"))?;
        Ok(dir.join("calendar-urls.json"))
    }

    fn load() -> HashMap<String, String> {
        file()
            .ok()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    fn write(map: &HashMap<String, String>) -> Result<(), String> {
        let path = file()?;
        let text = serde_json::to_string_pretty(map)
            .map_err(|e| format!("주소를 적지 못했습니다: {e}"))?;
        fs::write(&path, text).map_err(|e| format!("주소를 저장하지 못했습니다: {e}"))?;
        // 다른 사용자 계정에서는 읽지 못하게 합니다. 같은 계정으로 도는 앱은
        // 여전히 읽을 수 있고, 그것이 키체인을 내려놓으며 치른 값입니다.
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
        Ok(())
    }

    pub fn save(handle: &str, url: &str) -> Result<(), String> {
        let mut map = load();
        map.insert(handle.to_string(), url.to_string());
        write(&map)
    }

    /// 파일에 없으면 예전에 키체인에 넣어 둔 것을 한 번 옮겨 옵니다.
    ///
    /// 이 옮김이 마지막 키체인 접근입니다 — 여기서 암호를 한 번 묻고, 그 뒤로는
    /// 두 번 다시 묻지 않습니다. 사용자가 그 창을 취소하면 옮기지 못하지만,
    /// 그때는 캘린더를 다시 등록하면 됩니다. 창을 다시 띄우느니 다시 등록하는
    /// 편이 낫습니다.
    pub fn read(handle: &str) -> Result<String, String> {
        if let Some(url) = load().get(handle) {
            return Ok(url.clone());
        }

        let moved = keyring::Entry::new(OLD_KEYRING_SERVICE, handle)
            .ok()
            .and_then(|e| e.get_password().ok());

        if let Some(url) = moved {
            log::info!("캘린더 주소를 키체인에서 파일로 옮깁니다");
            save(handle, &url)?;
            // 옮겼으니 키체인 쪽은 지웁니다. 남겨 두면 다음 판이 또 물어봅니다.
            if let Ok(entry) = keyring::Entry::new(OLD_KEYRING_SERVICE, handle) {
                let _ = entry.delete_credential();
            }
            return Ok(url);
        }

        Err("저장된 주소를 찾을 수 없습니다. 캘린더를 다시 연결해 주세요.".to_string())
    }

    pub fn forget(handle: &str) -> Result<(), String> {
        let mut map = load();
        if map.remove(handle).is_some() {
            write(&map)?;
        }
        // 아직 옮겨오지 않은 예전 항목이 남아 있을 수 있습니다.
        if let Ok(entry) = keyring::Entry::new(OLD_KEYRING_SERVICE, handle) {
            let _ = entry.delete_credential();
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
pub use store::set_data_dir;

/// 이보다 오래 답이 없으면 끊습니다. 끝이 없으면 응답 없는 서버 하나가 다른
/// 캘린더의 갱신까지 앱을 끌 때까지 막습니다.
const FETCH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// 캘린더로 보기에는 너무 큰 응답
const MAX_BYTES: u64 = 20 * 1024 * 1024;

/// 받아 오지 못한 까닭. 사용자가 할 일이 서로 달라서 나눕니다.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", content = "message", rename_all = "camelCase")]
pub enum Failure {
    /// 주소를 고쳐야 합니다. 다시 눌러도 결과가 같습니다.
    Address(String),
    /// 인터넷이나 서버 사정입니다. 주소는 그대로 두고 나중에 다시 하면 됩니다.
    Temporary(String),
    /// 받아 왔지만 이 PC에 주소를 저장하지 못했습니다.
    Storage(String),
}

impl Failure {
    pub fn message(self) -> String {
        match self {
            Self::Address(m) | Self::Temporary(m) | Self::Storage(m) => m,
        }
    }
}

/// 처음 연결합니다. 캘린더를 실제로 받아 온 **뒤에만** 주소를 저장합니다.
///
/// 먼저 저장하고 실패하면 지우는 순서로는, 지우지 못했거나 그 사이에 앱이 꺼지면
/// 쓰지도 않는 비공개 주소가 저장소에 남습니다.
pub async fn connect(
    url: &str,
    save: impl FnOnce(&str) -> Result<(), String>,
) -> Result<String, Failure> {
    let text = fetch(url).await?;
    save(url).map_err(Failure::Storage)?;
    Ok(text)
}

pub async fn fetch(url: &str) -> Result<String, Failure> {
    use Failure::{Address, Temporary};
    // webcal://은 https로 바꿔 씁니다. 애플이 공유 링크를 그 꼴로 줍니다.
    let normalized = url
        .trim()
        .replacen("webcal://", "https://", 1)
        .replacen("webcals://", "https://", 1);

    if !normalized.starts_with("http://") && !normalized.starts_with("https://") {
        return Err(Address("주소는 https:// 또는 webcal://로 시작해야 합니다".to_string()));
    }
    let target = reqwest::Url::parse(&normalized)
        .map_err(|_| Address("주소 형식이 올바르지 않습니다. 처음부터 끝까지 다시 복사해 주세요.".to_string()))?;

    let response = reqwest::Client::builder()
        .timeout(FETCH_TIMEOUT)
        .build()
        .map_err(|e| Temporary(format!("연결을 준비하지 못했습니다: {e}")))?
        .get(target)
        .header("User-Agent", "GravityDue")
        .send()
        .await
        .map_err(describe)?;

    // 무엇을 고쳐야 할지 답에 담습니다. 상태 코드만 적으면 사용자는 주소가
    // 틀린 건지 캘린더가 비공개인 건지 알 수 없고, 둘은 할 일이 전혀 다릅니다.
    let status = response.status();
    if !status.is_success() {
        return Err(match status.as_u16() {
            404 | 410 => Address(
                "캘린더를 찾을 수 없습니다. 주소가 맞는지, 공개 주소라면 캘린더가 공개로 설정되어 있는지 확인해 주세요."
                    .to_string(),
            ),
            401 | 403 => Address(
                "캘린더에 접근할 수 없습니다. 비공개 주소를 재설정했다면 새 주소로 다시 연결해 주세요."
                    .to_string(),
            ),
            code @ (408 | 429 | 500..=599) => Temporary(format!(
                "캘린더 서버가 지금 응답하지 못합니다. 잠시 후 다시 시도해 주세요. (오류 {code})"
            )),
            code => Address(format!("이 주소에서 캘린더를 불러오지 못했습니다. (오류 {code})")),
        });
    }

    if response.content_length().is_some_and(|n| n > MAX_BYTES) {
        return Err(Address("캘린더가 너무 커서 불러올 수 없습니다.".to_string()));
    }

    let text = response.text().await.map_err(describe)?;
    // 캘린더를 보는 웹페이지 주소를 넣으면 응답은 성공인데 일정이 없습니다.
    // 그대로 두면 연결된 것처럼 보이면서 아무것도 나타나지 않습니다.
    if !text.contains("BEGIN:VCALENDAR") {
        return Err(Address(
            "캘린더 형식이 아닙니다. 웹페이지 주소가 아니라 iCal(.ics) 주소를 넣어 주세요.".to_string(),
        ));
    }
    Ok(text)
}

/// 화면에 보일 말. 주소는 빼고 적습니다 — 비공개 주소가 화면과 파일에 남습니다.
///
/// 서버 이름을 못 찾은 것은 오타일 수도, 인터넷이 끊긴 것일 수도 있어 여기서는 가릴
/// 수 없습니다. 틀렸다고 단정하지 않고 둘 다 적습니다. 인터넷이 끊긴 것이 분명하면
/// 화면 쪽에서 먼저 그렇게 말합니다(calendarLink.ts).
fn describe(err: reqwest::Error) -> Failure {
    Failure::Temporary(if err.is_timeout() {
        "응답 시간이 초과되었습니다. 잠시 후 다시 시도해 주세요.".to_string()
    } else if err.is_connect() {
        "캘린더 서버에 연결하지 못했습니다. 인터넷 연결을 확인하고, 연결이 정상이라면 주소에 오타가 없는지 확인해 주세요."
            .to_string()
    } else {
        format!("캘린더를 불러오지 못했습니다: {}", err.without_url())
    })
}

/// 접힌 줄을 폅니다.
///
/// iCalendar는 75옥텟마다 줄을 접고 다음 줄을 공백으로 시작합니다. 펴지 않으면
/// 긴 제목이 중간에서 잘립니다.
fn unfold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split("\r\n").flat_map(|l| l.split('\n')) {
        if line.starts_with(' ') || line.starts_with('\t') {
            out.push_str(&line[1..]);
        } else {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(line);
        }
    }
    out
}

struct Prop {
    value: String,
    params: HashMap<String, String>,
}

/// 따옴표 밖에서 처음 나오는 `mark`. 매개변수 값에 `:`나 `;`가 들어올 수
/// 있습니다(`TZID="(UTC+09:00) Seoul"`).
fn find_unquoted(text: &str, mark: char) -> Option<usize> {
    let mut quoted = false;
    text.char_indices().find_map(|(i, c)| {
        if c == '"' {
            quoted = !quoted;
        }
        (c == mark && !quoted).then_some(i)
    })
}

fn parse_prop(line: &str) -> Option<(String, Prop)> {
    let colon = find_unquoted(line, ':')?;
    let (mut head, value) = (&line[..colon], &line[colon + 1..]);
    let mut parts = Vec::new();
    while let Some(i) = find_unquoted(head, ';') {
        parts.push(&head[..i]);
        head = &head[i + 1..];
    }
    parts.push(head);

    let params = parts[1..]
        .iter()
        .filter_map(|p| p.split_once('='))
        .map(|(k, v)| (k.to_uppercase(), v.trim_matches('"').to_string()))
        .collect();
    Some((parts[0].to_uppercase(), Prop { value: value.to_string(), params }))
}

/// Outlook은 IANA 이름 대신 Windows 이름을 적습니다. 자주 만나는 것만 옮깁니다.
fn iana_name(tzid: &str) -> &str {
    match tzid {
        "Korea Standard Time" => "Asia/Seoul",
        "Tokyo Standard Time" => "Asia/Tokyo",
        "China Standard Time" => "Asia/Shanghai",
        "Taipei Standard Time" => "Asia/Taipei",
        "Singapore Standard Time" => "Asia/Singapore",
        "India Standard Time" => "Asia/Kolkata",
        "GMT Standard Time" => "Europe/London",
        "Romance Standard Time" => "Europe/Paris",
        "W. Europe Standard Time" => "Europe/Berlin",
        "Central Europe Standard Time" => "Europe/Budapest",
        "Eastern Standard Time" => "America/New_York",
        "Central Standard Time" => "America/Chicago",
        "Mountain Standard Time" => "America/Denver",
        "Pacific Standard Time" => "America/Los_Angeles",
        other => other,
    }
}

/// TZID가 있으면 그 시간대로, 없거나 모르는 이름이면 기기 시간대로 봅니다.
fn zone_of(prop: &Prop) -> Tz {
    prop.params
        .get("TZID")
        .and_then(|t| iana_name(t).parse::<chrono_tz::Tz>().ok())
        .map_or(Tz::LOCAL, Tz::Tz)
}

/// 일광 절약 시간이 시작되며 건너뛴 시각이면 한 시간 뒤로 봅니다.
fn in_zone(naive: NaiveDateTime, tz: Tz) -> Option<DateTime<Tz>> {
    tz.from_local_datetime(&naive)
        .earliest()
        .or_else(|| tz.from_local_datetime(&(naive + Duration::hours(1))).earliest())
}

/// 값 하나를 시각으로 바꿉니다. 종일이면 true를 함께 돌려줍니다.
///
/// 시간대를 버리지 않습니다. "매주 월요일 오전 8시"를 UTC로 옮기면 일요일이
/// 되어, 반복 규칙의 요일이 하루씩 어긋납니다.
fn to_instant(raw: &str, tz: Tz) -> Option<(DateTime<Tz>, bool)> {
    let raw = raw.trim();
    if raw.len() == 8 {
        let date = NaiveDate::parse_from_str(raw, "%Y%m%d").ok()?;
        return Some((in_zone(date.and_hms_opt(ALL_DAY_HOUR, ALL_DAY_MIN, 0)?, tz)?, true));
    }
    let (raw, tz) = match raw.strip_suffix('Z') {
        Some(utc) => (utc, Tz::UTC),
        None => (raw, tz),
    };
    let naive = NaiveDateTime::parse_from_str(raw, "%Y%m%dT%H%M%S").ok()?;
    Some((in_zone(naive, tz)?, false))
}

/// 쉼표로 늘어놓은 시각들(EXDATE, RDATE)
fn to_instants(prop: &Prop) -> impl Iterator<Item = (DateTime<Tz>, bool)> + '_ {
    let tz = zone_of(prop);
    prop.value.split(',').filter_map(move |raw| to_instant(raw, tz))
}

/// VEVENT 하나를 모은 것
#[derive(Default)]
struct Event {
    uid: Option<String>,
    summary: Option<String>,
    start: Option<(DateTime<Tz>, bool)>,
    rules: Vec<String>,
    extra: Vec<DateTime<Tz>>,
    skipped: Vec<(DateTime<Tz>, bool)>,
    /// 반복 중 한 회차만 고친 것이면, 원래 그 회차의 시각
    replaces: Option<(DateTime<Tz>, bool)>,
    cancelled: bool,
}

impl Event {
    fn repeating(&self) -> bool {
        !self.rules.is_empty() || !self.extra.is_empty()
    }
}

/// 텍스트를 회차 목록으로 폅니다.
///
/// `from`~`to` 바깥은 버립니다. 지난 것을 얼마나 남길지는 부르는 쪽이 정합니다 —
/// 무한정 펴면 매주 있는 수업이 학기 내내 쌓입니다.
pub fn expand(text: &str, from: DateTime<Utc>, to: DateTime<Utc>) -> Vec<Occurrence> {
    expand_at(text, from, to, Utc::now())
}

/// `now`를 받는 판. 테스트가 시계에 기대지 않게 합니다.
pub fn expand_at(
    text: &str,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    now: DateTime<Utc>,
) -> Vec<Occurrence> {
    // UID가 같은 것끼리 모읍니다. 한 회차만 옮기거나 지우면 캘린더는 계열을
    // 고치는 대신 같은 UID로 한 건을 더 보냅니다.
    let mut series: BTreeMap<String, Vec<Event>> = BTreeMap::new();
    let mut current: Option<Event> = None;
    // VEVENT 안의 VALARM에도 SUMMARY가 있습니다. 그것이 제목을 덮으면 안 됩니다.
    let mut nested = 0;

    for line in unfold(text).lines() {
        let line = line.trim_end();
        let Some((name, prop)) = parse_prop(line) else { continue };

        if name == "BEGIN" {
            if current.is_some() {
                nested += 1;
            } else if prop.value.eq_ignore_ascii_case("VEVENT") {
                current = Some(Event::default());
            }
            continue;
        }
        if name == "END" {
            if nested > 0 {
                nested -= 1;
            } else if let Some(mut event) = current.take() {
                if let Some(uid) = event.uid.take() {
                    series.entry(uid).or_default().push(event);
                }
            }
            continue;
        }

        let Some(event) = current.as_mut().filter(|_| nested == 0) else { continue };
        match name.as_str() {
            "UID" => event.uid = Some(prop.value),
            "SUMMARY" => event.summary = Some(unescape(&prop.value)),
            "DTSTART" => event.start = to_instant(&prop.value, zone_of(&prop)),
            "RECURRENCE-ID" => event.replaces = to_instant(&prop.value, zone_of(&prop)),
            "STATUS" => event.cancelled = prop.value.eq_ignore_ascii_case("CANCELLED"),
            "RRULE" => event.rules.push(prop.value),
            "RDATE" => event.extra.extend(to_instants(&prop).map(|(at, _)| at)),
            "EXDATE" => event.skipped.extend(to_instants(&prop)),
            _ => {}
        }
    }

    let mut out = Vec::new();
    for (uid, events) in series {
        collect(&uid, &events, from, to, now, &mut out);
    }
    out.sort_by_key(|o| o.due);
    out
}

/// `\,` `\n` 같은 이스케이프를 되돌립니다
fn unescape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next() {
                Some('n' | 'N') => out.push(' '),
                Some(other) => out.push(other),
                None => {}
            },
            _ => out.push(c),
        }
    }
    out.trim().to_string()
}

/// UID가 같은 일정들을 회차로 폅니다.
fn collect(
    uid: &str,
    events: &[Event],
    from: DateTime<Utc>,
    to: DateTime<Utc>,
    now: DateTime<Utc>,
    out: &mut Vec<Occurrence>,
) {
    let replaced: Vec<_> = events.iter().filter_map(|e| e.replaces).collect();
    let in_series = !replaced.is_empty() || events.iter().any(Event::repeating);

    let mut found = Vec::new();
    // 한 회차만 고친 쪽을 먼저 담습니다. 같은 시각이 겹치면 그쪽이 맞습니다.
    let (changed, masters): (Vec<&Event>, Vec<&Event>) =
        events.iter().filter(|e| !e.cancelled).partition(|e| e.replaces.is_some());
    for event in changed.into_iter().chain(masters) {
        // 마감은 일정이 시작되는 순간입니다(ALL_DAY_HOUR의 설명 참고).
        let Some((start, all_day)) = event.start else { continue };
        let starts = if event.repeating() && event.replaces.is_none() {
            let mut starts = occurrences(event, start, from, to);
            starts.retain(|at| !excluded(at, &event.skipped) && !excluded(at, &replaced));
            starts
        } else {
            vec![start]
        };
        let title = match event.summary.as_deref() {
            None | Some("") => "(제목 없음)",
            Some(title) => title,
        };
        found.extend(starts.into_iter().map(|at| (at.with_timezone(&Utc), title, all_day)));
    }
    found.sort_by_key(|(at, ..)| *at);

    // 반복 일정은 앞으로 올 것 중 몇 개만 남깁니다. 지난 회차는 그대로 두는데,
    // 놓친 수업은 개수가 아니라 창(from)이 이미 제한하고 있습니다.
    let mut upcoming = 0;
    let mut seen = HashSet::new();
    for (at, title, all_day) in found {
        if at < from || at > to || !seen.insert(at) {
            continue;
        }
        if in_series && at >= now {
            upcoming += 1;
            if upcoming > MAX_UPCOMING_PER_SERIES {
                break;
            }
        }
        out.push(Occurrence {
            uid: uid.to_string(),
            occurrence_key: format!("{uid}@{}", at.timestamp_millis()),
            title: title.to_string(),
            due: at.timestamp_millis(),
            all_day,
        });
    }
}

/// 제외 목록에 있는 회차인지. 날짜로만 적힌 것은 그날 전체를 뜻합니다.
fn excluded(at: &DateTime<Tz>, list: &[(DateTime<Tz>, bool)]) -> bool {
    list.iter().any(|(skip, whole_day)| {
        if *whole_day {
            skip.date_naive() == at.date_naive()
        } else {
            skip == at
        }
    })
}

/// 규칙 하나를 펴며 들여다볼 회차 수. 매일 반복이면 50년이 넘습니다.
const MAX_STEPS: usize = 20_000;

/// 반복을 펴는 일은 rrule 크레이트에 맡깁니다.
fn occurrences(
    event: &Event,
    start: DateTime<Tz>,
    from: DateTime<Utc>,
    to: DateTime<Utc>,
) -> Vec<DateTime<Tz>> {
    let mut out = event.extra.clone();
    if event.rules.is_empty() {
        out.push(start);
    }

    for rule in &event.rules {
        // 끝나는 날은 떼어 내 직접 봅니다. 크레이트는 날짜로만 적힌 UNTIL이나
        // 시작과 시간대가 다른 UNTIL을 오류로 치는데, 실제 캘린더에는 흔합니다.
        let (until, rest): (Vec<&str>, Vec<&str>) =
            rule.split(';').partition(|p| p.to_ascii_uppercase().starts_with("UNTIL="));
        let until = until
            .first()
            .and_then(|p| to_instant(&p[6..], start.timezone()))
            .map(|(at, _)| at);

        let set = rest
            .join(";")
            .parse::<RRule<Unvalidated>>()
            .and_then(|rule| rule.build(start));
        match set {
            Ok(set) => out.extend(
                set.limit()
                    .into_iter()
                    .take(MAX_STEPS)
                    .take_while(|at| *at <= to && until.is_none_or(|end| *at <= end))
                    .filter(|at| *at >= from),
            ),
            Err(err) => {
                log::warn!("반복 규칙을 읽지 못해 첫 회차만 씁니다: {err}");
                out.push(start);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::io::{Read, Write};

    const CALENDAR: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nEND:VCALENDAR\r\n";

    /// 정해 둔 답을 한 번 하는 서버. 시험이 바깥 인터넷에 기대지 않게 합니다.
    fn serve(status: &'static str, body: &'static str) -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/SYNTHETIC-TOKEN/basic.ics", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let _ = stream.read(&mut [0; 4096]);
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        });
        url
    }

    /// 연결해 보고, 결과와 함께 저장소에 들어간 주소를 돌려줍니다
    fn try_connect(url: &str) -> (Result<String, Failure>, Vec<String>) {
        let saved = RefCell::new(Vec::new());
        let result = tauri::async_runtime::block_on(connect(url, |u| {
            saved.borrow_mut().push(u.to_string());
            Ok(())
        }));
        (result, saved.into_inner())
    }

    #[test]
    fn 받아_온_주소만_저장한다() {
        let url = serve("200 OK", CALENDAR);
        let (result, saved) = try_connect(&url);
        assert!(result.is_ok());
        assert_eq!(saved, [url]);
    }

    #[test]
    fn 잘못된_주소는_한_번도_저장하지_않는다() {
        for url in [
            "그냥 글자".to_string(),
            "ftp://example.invalid/a.ics".to_string(),
            "https://".to_string(),
            serve("404 Not Found", ""),
            serve("403 Forbidden", ""),
            serve("200 OK", "<html>캘린더 웹페이지</html>"),
        ] {
            let (result, saved) = try_connect(&url);
            assert!(matches!(result, Err(Failure::Address(_))), "{url}: {result:?}");
            assert!(saved.is_empty(), "{url}: 저장됨");
        }
    }

    #[test]
    fn 일시적인_장애는_주소_탓으로_돌리지_않고_저장도_하지_않는다() {
        // 잡았다가 놓은 포트라 아무도 듣고 있지 않습니다
        let closed = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
        for url in [
            serve("503 Service Unavailable", ""),
            serve("429 Too Many Requests", ""),
            format!("http://{closed}/SYNTHETIC-TOKEN/basic.ics"),
        ] {
            let (result, saved) = try_connect(&url);
            let Err(Failure::Temporary(message)) = result else {
                panic!("{url}: {result:?}");
            };
            assert!(!message.contains("SYNTHETIC-TOKEN"), "안내에 주소가 들어갔습니다: {message}");
            assert!(saved.is_empty(), "{url}: 저장됨");
        }
    }

    #[test]
    fn 저장하지_못하면_연결도_실패다() {
        let url = serve("200 OK", CALENDAR);
        let result = tauri::async_runtime::block_on(connect(&url, |_| Err("가득 참".to_string())));
        assert_eq!(result, Err(Failure::Storage("가득 참".to_string())));
    }

    #[cfg(windows)]
    #[test]
    fn 없던_주소와_지우지_못한_주소를_구분한다() {
        use keyring::Error;
        assert!(store::deleted(Ok(())).is_ok());
        assert!(store::deleted(Err(Error::NoEntry)).is_ok());
        assert!(store::deleted(Err(Error::NoStorageAccess("거부됨".into()))).is_err());
        // 실제 저장소에서도 없는 항목은 지운 것으로 칩니다
        assert_eq!(forget_url("cal-unit-test-never-saved"), Ok(()));
    }

    fn at(s: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(s).unwrap().with_timezone(&Utc)
    }

    const SAMPLE: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\n\
BEGIN:VEVENT\r\nUID:one\r\nSUMMARY:확률론 과제 3\r\nDTSTART:20260820T090000Z\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:allday\r\nSUMMARY:졸업요건 신청\r\nDTSTART;VALUE=DATE:20260821\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:weekly\r\nSUMMARY:자료구조 수업\r\nDTSTART:20260817T010000Z\r\nRRULE:FREQ=WEEKLY;COUNT=4\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:gone\r\nSUMMARY:취소된 것\r\nDTSTART:20260820T100000Z\r\nSTATUS:CANCELLED\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";

    #[test]
    fn 취소된_일정은_빼고_읽는다() {
        let all = expand(SAMPLE, at("2026-08-01T00:00:00Z"), at("2026-10-01T00:00:00Z"));
        assert!(all.iter().all(|o| o.uid != "gone"), "취소된 일정이 들어왔습니다");
    }

    /// 주간 수업이 넉 달치로 펴지지 않아야 합니다.
    ///
    /// 일회성 마감은 넉 달 앞도 봐야 하지만, 매주 있는 수업까지 그렇게 펴면
    /// 과목 하나가 열일곱 장이 됩니다. 15주 뒤 수업은 지금 아무것도 바꾸지
    /// 않으므로 자리만 먹습니다.
    #[test]
    fn 반복_일정은_다가오는_몇_회차만_내놓는다() {
        // 8/17부터 매주, 종료 없음 — 그냥 두면 넉 달치가 나옵니다
        let endless = "BEGIN:VCALENDAR\r\n\r\nBEGIN:VEVENT\r\n\r\nUID:class\r\n\r\nSUMMARY:자료구조\r\n\r\nDTSTART:20260817T010000Z\r\n\r\nRRULE:FREQ=WEEKLY\r\n\r\nEND:VEVENT\r\n\r\nEND:VCALENDAR\r\n\r\n";

        let now = at("2026-08-18T00:00:00Z");
        let all = expand_at(
            endless,
            now - Duration::days(7),
            now + Duration::days(120),
            now,
        );

        let upcoming = all.iter().filter(|o| o.due > now.timestamp_millis()).count();
        assert_eq!(
            upcoming, MAX_UPCOMING_PER_SERIES,
            "반복 일정이 {upcoming}회차나 나왔습니다"
        );
    }

    /// 반복이 아닌 마감은 멀어도 그대로 둡니다 — 논문 마감이 그렇습니다.
    #[test]
    fn 일회성_마감은_멀어도_남는다() {
        let far = "BEGIN:VCALENDAR\r\n\r\nBEGIN:VEVENT\r\n\r\nUID:thesis\r\n\r\nSUMMARY:논문 마감\r\n\r\nDTSTART:20261201T000000Z\r\n\r\nEND:VEVENT\r\n\r\nEND:VCALENDAR\r\n\r\n";
        let now = at("2026-08-18T00:00:00Z");
        let all = expand_at(far, now - Duration::days(7), now + Duration::days(120), now);
        assert_eq!(all.len(), 1, "먼 일회성 마감이 사라졌습니다");
    }

    #[test]
    fn 반복_일정은_회차마다_다른_키를_가진다() {
        let now = at("2026-08-01T00:00:00Z");
        let all = expand_at(SAMPLE, now, at("2026-10-01T00:00:00Z"), now);
        let weekly: Vec<_> = all.iter().filter(|o| o.uid == "weekly").collect();
        assert!(!weekly.is_empty(), "반복 일정이 하나도 안 나왔습니다");

        // 개수가 아니라 겹치지 않는다는 것을 잽니다. 개수는 상한이 정하지만,
        // 키가 겹치면 한 번 체크에 학기 전체가 완료 처리됩니다.
        let keys: std::collections::HashSet<_> =
            weekly.iter().map(|o| o.occurrence_key.clone()).collect();
        assert_eq!(keys.len(), weekly.len(), "회차 키가 겹칩니다");
    }

    #[test]
    fn 종일_일정은_그날_끝으로_본다() {
        let all = expand(SAMPLE, at("2026-08-01T00:00:00Z"), at("2026-10-01T00:00:00Z"));
        let day = all.iter().find(|o| o.uid == "allday").expect("종일 일정이 없습니다");
        assert!(day.all_day);

        let local = chrono::Local.timestamp_millis_opt(day.due).unwrap();
        assert_eq!(local.format("%H:%M").to_string(), "23:59");
    }

    /// 며칠에 걸친 종일 일정도 시작하는 날이 마감입니다.
    ///
    /// 준비가 끝나 있어야 하는 날은 시작일이고, 끝나는 날은 아무 행동도 요구하지
    /// 않습니다. 마지막 날로 잡으면 시험 첫날에 위젯이 "아직 이틀 남음"이라고
    /// 말합니다 — 이미 시험 중인데도요.
    #[test]
    fn 여러_날_종일_일정도_시작하는_날이_마감이다() {
        // DTEND는 그날을 포함하지 않으므로 8/24는 곧 8/23까지를 뜻합니다
        let span = "BEGIN:VCALENDAR\n\nBEGIN:VEVENT\n\nUID:exam\n\nSUMMARY:시험 기간\n\nDTSTART;VALUE=DATE:20260821\n\nDTEND;VALUE=DATE:20260824\n\nEND:VEVENT\n\nEND:VCALENDAR\n\n";
        let now = at("2026-08-01T00:00:00Z");
        let all = expand_at(span, now, at("2026-10-01T00:00:00Z"), now);
        let one = all.first().expect("일정이 없습니다");

        let local = chrono::Local.timestamp_millis_opt(one.due).unwrap();
        assert_eq!(local.format("%m/%d %H:%M").to_string(), "08/21 23:59");
    }

    /// 시각이 있는 여러 날 일정은 시작이 마감입니다. 컨퍼런스에 이튿날 가면
    /// 이미 놓친 것이지, 마지막 날까지 여유가 있는 것이 아닙니다.
    #[test]
    fn 시각_있는_여러_날_일정은_시작이_마감이다() {
        let conf = "BEGIN:VCALENDAR\n\nBEGIN:VEVENT\n\nUID:conf\n\nSUMMARY:학회\n\nDTSTART:20260821T010000Z\n\nDTEND:20260823T080000Z\n\nEND:VEVENT\n\nEND:VCALENDAR\n\n";
        let now = at("2026-08-01T00:00:00Z");
        let all = expand_at(conf, now, at("2026-10-01T00:00:00Z"), now);
        assert_eq!(
            all[0].due,
            at("2026-08-21T01:00:00Z").timestamp_millis(),
            "시작 시각이 아닌 값이 마감으로 잡혔습니다"
        );
    }

    #[test]
    fn 창_바깥은_버린다() {
        // 8월 18일 이후만 봅니다 — 첫 수업(8/17)은 빠져야 합니다
        let from = at("2026-08-18T00:00:00Z");
        let all = expand_at(SAMPLE, from, at("2026-10-01T00:00:00Z"), from);
        assert!(
            all.iter().all(|o| o.due >= from.timestamp_millis()),
            "창 밖 회차가 남아 있습니다"
        );
        assert!(
            all.iter().any(|o| o.uid == "weekly"),
            "창 안의 회차까지 사라졌습니다"
        );
    }

    #[test]
    fn 접힌_줄을_편다() {
        let folded = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nUID:x\r\nSUMMARY:아주 긴 제\r\n 목입니다\r\nDTSTART:20260820T090000Z\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let all = expand(folded, at("2026-08-01T00:00:00Z"), at("2026-10-01T00:00:00Z"));
        assert_eq!(all[0].title, "아주 긴 제목입니다");
    }

    /// 한국 시각 기준 회차 목록. `now`는 2026-12-22(화) 정오입니다.
    fn seoul(events: &str) -> Vec<String> {
        let now = at("2026-12-22T03:00:00Z");
        let text = format!("BEGIN:VCALENDAR\n{events}\nEND:VCALENDAR\n");
        expand_at(&text, now - Duration::days(7), now + Duration::days(120), now)
            .iter()
            .map(|o| {
                let due = chrono_tz::Asia::Seoul.timestamp_millis_opt(o.due).unwrap();
                format!("{} {}", due.format("%m/%d %H:%M"), o.title)
            })
            .collect()
    }

    fn event(body: &str) -> String {
        format!("BEGIN:VEVENT\nUID:x\nSUMMARY:일정\n{body}\nEND:VEVENT")
    }

    #[test]
    fn 오전_9시_이전_반복도_요일과_날짜가_맞다() {
        let weekly = event("DTSTART;TZID=Asia/Seoul:20261207T080000\nRRULE:FREQ=WEEKLY;BYDAY=MO,WE");
        assert_eq!(
            seoul(&weekly),
            ["12/16 08:00 일정", "12/21 08:00 일정", "12/23 08:00 일정", "12/28 08:00 일정"]
        );
        let monthly = event("DTSTART;TZID=Asia/Seoul:20261201T080000\nRRULE:FREQ=MONTHLY;BYMONTHDAY=1");
        assert_eq!(seoul(&monthly), ["01/01 08:00 일정", "02/01 08:00 일정"]);
    }

    #[test]
    fn 오래전에_시작한_매일_반복도_오늘까지_이어진다() {
        let daily = event("DTSTART;TZID=Asia/Seoul:20200101T130000\nRRULE:FREQ=DAILY");
        let all = seoul(&daily);
        assert_eq!(all.last().unwrap(), "12/23 13:00 일정");
        assert_eq!(all.len(), 9);
    }

    #[test]
    fn 제외한_날은_날짜로_적혀도_빠진다() {
        let dates = event("DTSTART;TZID=Asia/Seoul:20261202T100000\nRRULE:FREQ=WEEKLY\nEXDATE;VALUE=DATE:20261216,20261223");
        assert_eq!(seoul(&dates), ["12/30 10:00 일정", "01/06 10:00 일정"]);
        let times = event("DTSTART;TZID=Asia/Seoul:20261202T100000\nRRULE:FREQ=WEEKLY\nEXDATE;TZID=Asia/Seoul:20261223T100000\nEXDATE:20261230T010000Z");
        assert_eq!(seoul(&times), ["12/16 10:00 일정", "01/06 10:00 일정", "01/13 10:00 일정"]);
    }

    #[test]
    fn 한_회차만_옮기거나_지우면_원래_자리는_비운다() {
        let master = event("DTSTART;TZID=Asia/Seoul:20261202T100000\nRRULE:FREQ=WEEKLY");
        let one = |rest: &str| {
            format!("{master}\nBEGIN:VEVENT\nUID:x\nSUMMARY:변경\nRECURRENCE-ID;TZID=Asia/Seoul:20261223T100000\n{rest}\nEND:VEVENT")
        };
        assert_eq!(
            seoul(&one("DTSTART;TZID=Asia/Seoul:20261224T150000")),
            ["12/16 10:00 일정", "12/24 15:00 변경", "12/30 10:00 일정"]
        );
        assert_eq!(
            seoul(&one("DTSTART;TZID=Asia/Seoul:20261223T100000")),
            ["12/16 10:00 일정", "12/23 10:00 변경", "12/30 10:00 일정"]
        );
        assert_eq!(
            seoul(&one("DTSTART;TZID=Asia/Seoul:20261223T100000\nSTATUS:CANCELLED")),
            ["12/16 10:00 일정", "12/30 10:00 일정", "01/06 10:00 일정"]
        );
    }

    #[test]
    fn 끝나는_날을_어떤_꼴로_적어도_지킨다() {
        for until in ["20261223", "20261223T145959Z", "20261223T235959"] {
            let rule = event(&format!("DTSTART;TZID=Asia/Seoul:20261202T100000\nRRULE:FREQ=WEEKLY;UNTIL={until}"));
            assert_eq!(seoul(&rule), ["12/16 10:00 일정", "12/23 10:00 일정"], "{until}");
        }
    }

    #[test]
    fn 알림의_제목이_일정_제목을_덮지_않는다() {
        let alarm = event("DTSTART:20261224T030000Z\nBEGIN:VALARM\nSUMMARY:Alarm\nEND:VALARM");
        assert_eq!(seoul(&alarm), ["12/24 12:00 일정"]);
    }

    #[test]
    fn 여러_꼴의_시간대를_읽는다() {
        for (tz, want) in [
            ("Korea Standard Time", "12/24 10:00 일정"),
            ("Pacific Standard Time", "12/25 03:00 일정"),
            ("America/New_York", "12/25 00:00 일정"),
        ] {
            assert_eq!(seoul(&event(&format!("DTSTART;TZID={tz}:20261224T100000"))), [want], "{tz}");
        }
        assert_eq!(seoul(&event("DTSTART;TZID=\"(UTC+09:00) Seoul\":20261224T100000")).len(), 1);
    }

    #[test]
    fn 망가진_내용에도_멈추지_않는다() {
        for body in [
            "DTSTART:2026133",
            "DTSTART:날짜아님",
            "DTSTART;VALUE=DATE:가나다",
            "DTSTART:20260101T000000Z\nRRULE:FREQ=SECONDLY",
            "DTSTART:20260101T000000Z\nRRULE:FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=30",
            "DTSTART:20260101T000000Z\nRRULE:UNTIL=",
            "DTSTART:20260101T000000Z\nRRULE:엉터리",
        ] {
            seoul(&event(body));
        }
    }

    #[test]
    fn 이스케이프를_차례대로_푼다() {
        assert_eq!(unescape(r"C:\\new\, 회의\n2부"), r"C:\new, 회의 2부");
    }
}
