# GravityDue 개인정보처리방침

시행일: 2026년 12월 23일

[English](#privacy-policy-english)

GravityDue는 할 일과 마감을 보여 주는 데스크톱 위젯입니다. **개발자는 사용자의 개인정보를 수집하지 않습니다.** 회원 가입, 광고, 사용 통계 수집이 없고, 개발자가 운영하는 서버도 없습니다.

## 이 기기에 저장하는 정보

다음 정보는 기본적으로 사용자의 기기에 저장되며 개발자에게 전송되지 않습니다. 할 일을 파일로 내보내면 다운로드 폴더에 저장하며, 이 파일에 캘린더 주소는 넣지 않습니다.

| 정보 | 용도 |
| --- | --- |
| 할 일, 주제, 마감, 완료 기록 | 위젯에 표시. 파일 손상에 대비해 같은 폴더에 백업 파일도 둡니다. |
| 앱 설정과 창 위치 | 사용하던 상태 유지 |
| 구독한 캘린더의 주소 | 캘린더 일정 가져오기. Windows에서는 자격 증명 관리자에, macOS에서는 앱 데이터 폴더에 저장합니다. |
| 캘린더에서 마지막으로 가져온 일정 | 인터넷에 연결되지 않았을 때 표시 |
| 오류 기록 | 문제 원인 확인. 주제 이름과 할 일 개수가 포함될 수 있습니다. |

### 운영체제나 클라우드 서비스의 백업

사용자가 운영체제의 백업 기능이나 클라우드 동기화 서비스를 쓰면, 그 서비스의 설정과 정책에 따라 위 정보의 일부가 외부 저장소에 백업될 수 있습니다. 개발자는 이 백업 데이터를 수집하거나 조회하지 않습니다.

운영체제의 자동 백업만으로 모든 데이터가 복원된다고 보장할 수는 없습니다. 중요한 할 일은 앱의 `설정 → 백업`에서 파일로 내보내 따로 보관하세요. 이 파일에는 할 일, 주제, 완료 기록, 알림 설정이 들어갑니다.

## 인터넷에 연결하는 경우

앱은 다음 경우에만 외부 서버에 연결합니다. 연결을 받는 서버는 사용자의 IP 주소를 알 수 있으며, 그 처리는 해당 서비스의 개인정보처리방침을 따릅니다.

- **캘린더 구독:** 사용자가 캘린더 주소를 등록하면 그 주소의 서버에서 일정을 주기적으로 가져옵니다. 할 일이나 완료 기록은 보내지 않습니다. 구독하지 않으면 연결하지 않습니다.
- **업데이트:** GitHub에서 받은 설치 버전은 새 버전이 있는지 GitHub에서 주기적으로 확인하고, 사용자가 설치를 선택하면 다운로드합니다. Microsoft Store 버전은 GitHub에 연결하지 않으며 Microsoft Store가 업데이트합니다.

## 제3자 제공

개발자는 사용자의 정보를 수집하지 않으므로 제3자에게 판매하거나 제공하는 정보도 없습니다.

## 정보를 삭제하는 방법

- **할 일과 캘린더 구독:** 앱에서 삭제할 수 있습니다. 구독을 삭제하면 저장된 캘린더 주소도 지워집니다.
- **설치 버전:** 제거할 때 "앱 데이터 삭제"를 선택하면 할 일, 설정, 기록이 지워집니다. 이전 이름인 Gravitask로 쓰던 데이터도 함께 지워집니다.
- **Microsoft Store 버전:** 앱을 제거하면 앱 전용 폴더의 데이터가 지워집니다. 설치 버전을 먼저 사용했다면 `%APPDATA%`의 `io.github.minstaar.gravitydue`나 `io.github.minstaar.gravitask`(이전 이름) 폴더에 데이터가 남을 수 있으며, 이 폴더를 직접 지울 수 있습니다.
- **캘린더 주소:** 구독을 삭제하지 않고 앱을 제거하면 Windows 자격 증명 관리자에 `gravitydue-calendar`나 `gravitask-calendar`(이전 이름) 항목이 남을 수 있습니다. 앱을 제거하기 전에 구독을 삭제하거나 자격 증명 관리자에서 직접 지울 수 있습니다.

## 변경과 문의

내용이 바뀌면 이 문서를 고치고 시행일을 갱신합니다. 이전 내용은 이 저장소의 변경 이력에서 볼 수 있습니다.

문의는 [GitHub Issues](https://github.com/minstaar/gravitydue/issues)에 남겨 주세요. 누구나 볼 수 있는 곳이므로 캘린더 주소 같은 개인정보는 적지 마세요.

---

# Privacy Policy (English)

Effective date: December 23, 2026

GravityDue is a desktop widget that shows your tasks and deadlines. **The developer does not collect your personal information.** There are no accounts, ads or analytics, and the developer runs no servers.

## Information stored on your device

By default, the following is stored on your device. It is never sent to the developer. If you export your tasks, the file is saved to your Downloads folder and does not include calendar addresses.

- Tasks, topics, deadlines and completion history, with a backup copy in the same folder in case a file is damaged
- App settings and window position
- Addresses of calendars you subscribe to (in Credential Manager on Windows, in the app data folder on macOS)
- The most recently fetched calendar events, so they can be shown offline
- Error logs, which may include topic names and the number of tasks

### Backups by your operating system or cloud services

If you use your operating system's backup feature or a cloud sync service, some of this information may be backed up to external storage, depending on that service's settings and policies. The developer does not collect or view these backups.

Automatic backups by the operating system are not guaranteed to restore all of your data. To keep a copy of important tasks, export them to a file from the backup section of the app's settings. The file contains your tasks, topics, completion history and notification settings.

## When the app connects to the internet

The app connects to external servers only in the cases below. Those servers can see your IP address, and their own privacy policies apply.

- **Calendar subscriptions:** If you add a calendar address, the app periodically fetches events from that server. Your tasks and completion history are not sent. Without a subscription, no connection is made.
- **Updates:** The version installed from GitHub periodically checks GitHub for a new version and downloads it when you choose to install it. The Microsoft Store version does not connect to GitHub; Microsoft Store updates it.

## Sharing with third parties

The developer collects no information, so none is sold or shared.

## Deleting your information

- You can delete tasks and calendar subscriptions in the app. Deleting a subscription also deletes its stored address.
- **Installer version:** Choose to delete app data when uninstalling to remove tasks, settings and logs. This also removes data kept from when the app was named Gravitask.
- **Microsoft Store version:** Uninstalling removes data in the app's private folder. If you used the installer version first, data may remain in the `io.github.minstaar.gravitydue` or `io.github.minstaar.gravitask` (former name) folder under `%APPDATA%`, which you can delete yourself.
- If you uninstall without deleting your subscriptions, `gravitydue-calendar` or `gravitask-calendar` (former name) entries may remain in Windows Credential Manager. You can delete them there.

## Changes and contact

If this policy changes, this document and its effective date will be updated. Earlier versions are available in this repository's history.

For questions, open an issue on [GitHub Issues](https://github.com/minstaar/gravitydue/issues). Issues are public, so please do not include personal information such as calendar addresses.
