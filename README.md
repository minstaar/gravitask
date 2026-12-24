<div align="center">

# GravityDue

**Feel the gravity of your deadlines.**

남은 시간을 카드의 높이로 보여 주는 할 일 관리 앱입니다.

<a href="https://apps.microsoft.com/detail/9P6PJJL1ZNDD"><picture><source media="(prefers-color-scheme: dark)" srcset="https://get.microsoft.com/images/ko%20light.svg"><img src="https://get.microsoft.com/images/ko%20dark.svg" width="200" alt="Microsoft Store에서 다운로드"></picture></a>

[Microsoft Store에서 설치](https://apps.microsoft.com/detail/9P6PJJL1ZNDD) · [GitHub에서 설치 파일 받기](https://github.com/minstaar/gravitydue/releases/latest)

<a href="https://github.com/minstaar/gravitydue/releases/latest"><picture><source media="(prefers-color-scheme: dark)" srcset="https://img.shields.io/github/v/release/minstaar/gravitydue?label=release&color=E4E6EB"><img src="https://img.shields.io/github/v/release/minstaar/gravitydue?label=release&color=191C26" alt="최신 릴리스"></picture></a>
<a href="https://github.com/minstaar/gravitydue/actions/workflows/check.yml"><img src="https://github.com/minstaar/gravitydue/actions/workflows/check.yml/badge.svg?branch=main" alt="검사"></a>
<a href="LICENSE"><picture><source media="(prefers-color-scheme: dark)" srcset="https://img.shields.io/github/license/minstaar/gravitydue?color=E4E6EB"><img src="https://img.shields.io/github/license/minstaar/gravitydue?color=191C26" alt="MIT 라이선스"></picture></a>

![업무, 학업, 생활 할 일이 마감 순서대로 놓인 GravityDue 위젯](docs/hero.png)

</div>

## 마감이 카드를 끌어내립니다

![시간이 지나면서 할 일 카드가 24h 선을 넘어 DUE 선으로 내려오고, 기한이 지난 카드를 완료하는 모습](docs/demo.gif)

| 카드의 위치 | 뜻 |
| --- | --- |
| `24h` 선 위 | 마감까지 하루 넘게 남았습니다. 가까운 일이 아래에 놓입니다. |
| `24h`와 `DUE` 사이 | 24시간 안에 끝내야 합니다. 시간이 지나는 만큼 내려옵니다. |
| `DUE` 선 아래 | 기한이 지났습니다. |

주제를 나눠도 모두 같은 시간축을 쓰므로, 업무와 약속처럼 성격이 다른 일도 높이만 보고 비교할 수 있습니다.

## 개발 배경

할 일 목록은 보통 적은 순서나 날짜 글자로 마감을 보여 줍니다. 무엇이 급한지 알려면 앱을 열고 날짜를 하나씩 비교해야 합니다. 과제와 업무, 약속이 서로 다른 목록에 있으면 비교하기가 더 어렵습니다.

GravityDue는 두 가지를 바꿨습니다. 날짜를 읽고 계산하는 일은 카드의 높이가 대신하고, 앱을 여는 일은 바탕화면에 늘 떠 있는 위젯이 대신합니다.

## 주요 기능

- **한 줄 입력:** 할 일 하나를 적을 때마다 날짜와 시각을 따로 고르지 않도록, `보고서 내일 오후 6시`처럼 적으면 알아서 나눕니다.
- **반복 일정:** 매주 하는 운동이나 매달 내는 월세를 다시 적지 않아도 됩니다. `매주 월수금 운동`, `매월 1일 월세`처럼 한 번 등록하면 다음 회차가 이어집니다.
- **캘린더 연동:** 캘린더의 일정과 할 일을 번갈아 확인하지 않도록, Google 캘린더와 iCloud 캘린더의 일정을 같은 시간축에 놓습니다.
- **마감 알림:** 위젯을 보고 있지 않을 때도 놓치지 않도록 마감 24시간 전과 1시간 전에 알려 줍니다.
- **바탕화면 위젯:** 작업 중인 창을 가리지 않게 바탕화면에 머뭅니다. 필요할 때는 `Ctrl` + `Alt` + `G`로 불러옵니다.
- **백업:** PC를 바꿔도 이어서 쓸 수 있게 할 일을 파일로 저장하고 불러옵니다.

회원 가입 없이 사용할 수 있으며, 할 일은 내 PC에 저장됩니다. 개발자는 사용자의 할 일 데이터를 수집하지 않습니다. [개인정보처리방침](PRIVACY.md)

## 설치 및 사용 방법

### 설치

Windows 10·11 64비트(x64)에서 무료로 사용할 수 있습니다. [Microsoft Store](https://apps.microsoft.com/detail/9P6PJJL1ZNDD)에서 설치하는 방법을 권합니다.

Microsoft Store를 쓸 수 없다면 [최신 릴리스](https://github.com/minstaar/gravitydue/releases/latest)의 `Assets`에서 이름이 `x64-setup.exe`로 끝나는 파일을 받아 실행하세요.

| | Microsoft Store (권장) | GitHub 설치 파일 |
| --- | --- | --- |
| 필요한 Windows | 10 버전 2004 이상, 11 | 10, 11 |
| 설치할 때 | Microsoft가 서명한 패키지를 설치합니다. | 코드 서명이 없어 SmartScreen 경고가 표시될 수 있습니다. |
| 새 버전 | Microsoft Store가 업데이트합니다. | 앱이 GitHub에서 확인하고, `설정`에서 설치합니다. |

**둘 중 하나만 설치하세요.** 이미 GitHub 설치 파일로 쓰고 있다면 그대로 써도 됩니다.

<details>
<summary><b>GitHub 설치본에서 Microsoft Store 버전으로 옮기기</b></summary>

할 일과 설정, 캘린더 연결은 그대로 이어지고, 자동 실행만 다시 켜면 됩니다.

1. `설정 → 백업`에서 할 일을 파일로 내보내 둡니다. 문제가 생겼을 때 되돌리는 데 씁니다.
2. 알림 영역의 GravityDue 아이콘에서 앱을 종료합니다. Microsoft Store 버전을 설치해 실행하고, 할 일이 그대로 보이는지 확인합니다.
3. Microsoft Store 버전도 종료한 뒤 GitHub 설치본을 제거합니다. 앱 목록에 GravityDue가 두 개 보이면 게시자가 `minstaar`인 쪽입니다. Microsoft Store 버전의 게시자는 `minstar`입니다.
4. Microsoft Store 버전을 다시 실행하고, 자동 실행을 쓰고 있었다면 `설정`에서 켭니다.

**주의:** 3번에서 **애플리케이션 데이터 삭제하기**를 선택하지 마세요. 두 버전이 같은 파일을 쓰므로 Microsoft Store 버전의 할 일과 설정, 캘린더 연결까지 지워집니다. 이미 지웠다면 1번에서 내보낸 파일을 `설정 → 백업`에서 가져오세요. 캘린더는 주소를 다시 등록해야 합니다.

</details>

버전별로 바뀐 점은 [변경 내역](CHANGELOG.md)에 있습니다.

### 사용

입력칸에 `서류 제출 내일 오후 6시`를 적고 `Enter`를 누르세요. 인식한 날짜와 시각은 입력칸 아래에서 확인하고 바꿀 수 있습니다.

| 작업 | 조작 |
| --- | --- |
| 할 일 완료 | 카드 왼쪽의 동그라미를 클릭합니다. |
| 수정 또는 삭제 | 카드를 마우스 오른쪽 버튼으로 클릭합니다. |
| 완료, 삭제, 건너뛰기 되돌리기 | 위젯에서 `Ctrl` + `Z`를 누릅니다. |
| 위젯을 앞으로 가져오기 | `Ctrl` + `Alt` + `G`를 누르거나, Windows 알림 영역의 GravityDue 아이콘에서 `위젯 표시`를 선택합니다. |
| 한 화면에 보이는 주제 수 조절 | 왼쪽이나 오른쪽 가장자리를 좌우로 끕니다. 6개까지 펼칠 수 있습니다. |
| 표시 영역의 높이 조절 | 아래쪽 가장자리를 위아래로 끕니다. |

마감 알림과 자동 실행은 `설정`에서 켜고 끕니다. `Ctrl` + `Alt` + `G`를 다른 프로그램이 쓰고 있다면 `설정 → 단축키`에서 다른 조합으로 바꾸거나 끌 수 있습니다.

<details>
<summary><b>반복 일정과 캘린더</b></summary>

- 반복 일정은 다음 회차만 카드로 표시됩니다. 이번 회차만 넘기려면 카드 메뉴에서 `이번만 건너뛰기`를 선택하세요.
- Google 캘린더나 iCloud 캘린더의 구독 주소(ICS)를 `설정 → 캘린더 연동`에 등록하세요. 주소를 찾는 순서도 그 화면에 있습니다. 일정의 제목이나 시각은 원본 캘린더에서 수정합니다. 위젯에서 누른 완료는 GravityDue 안에만 기록됩니다.
- 구독 주소는 비밀번호처럼 다뤄 주세요. 주소를 아는 사람은 누구나 일정을 볼 수 있습니다. iCloud는 캘린더를 공개로 바꿔야 주소가 생기며, GravityDue에서 연결을 해제해도 공개 설정은 그대로 남습니다.
- 캘린더 주소를 등록하면 일정을 가져오기 위해 앱이 그 주소의 서버에 주기적으로 연결합니다. 할 일이나 완료 기록은 보내지 않습니다. 자세한 내용은 [개인정보처리방침](PRIVACY.md)에 있습니다.

</details>

<details>
<summary><b>백업과 PC 옮기기</b></summary>

`설정 → 백업`에서 할 일, 주제, 완료 기록, 알림 설정을 파일 하나로 내보냅니다. 파일은 다운로드 폴더에 저장됩니다. 가져올 때는 지금 있는 할 일을 그대로 두고 파일에만 있는 항목을 추가합니다. 캘린더 주소는 파일에 넣지 않으므로 옮긴 PC에서 다시 연결하세요.

</details>

## 기술 스택 및 시스템 구조

| 영역 | 기술 |
| --- | --- |
| 위젯 화면 | Svelte 5, TypeScript |
| 창, 저장, 캘린더, 알림 | Rust, Tauri 2 |
| 배포 | GitHub Actions, NSIS, MSIX |

```mermaid
flowchart TB
  G["Google · iCloud 캘린더"] --> I["캘린더 가져오기 · Rust"]
  P["한국어 입력 해석 · Svelte"] --> S["할 일 상태 · Svelte"]
  I --> S
  S <--> F["파일 저장과 복구 · Rust"]
  S --> L["마감 위치 계산 · Svelte"]
  L --> C["카드가 놓인 위젯"]
  W["바탕화면 창 유지 · Rust"] --> C
```

바탕화면 위에 창을 유지하는 방법, 카드 배치, 저장 방식을 고른 이유는 [설계 노트](DESIGN.md)에 적었습니다. 설치 파일과 업데이트 서명은 [배포 문서](docs/release.md)에 있습니다.

<details>
<summary><b>개발 환경에서 실행하기</b></summary>

Node.js 22 LTS의 최신 패치를 사용하세요. Windows 위젯을 실행하려면 Rust, Microsoft C++ Build Tools, WebView2가 필요합니다. [Tauri 개발 환경 안내](https://v2.tauri.app/start/prerequisites/)

```powershell
npm ci
npm run tauri dev
```

`npm run dev`는 브라우저에서 화면을 미리 볼 때 씁니다. `npm run check`는 타입을 확인하고, `npm test`는 입력 해석, 마감 표시, 카드 배치, 반복 규칙, 백업 파일을 검사합니다.

macOS용 코드도 있지만 컴파일만 확인하며 설치 파일은 제공하지 않습니다.

</details>

## 라이선스 및 이전 이름

[MIT 라이선스](LICENSE)로 공개합니다.

GravityDue의 이전 이름은 Gravitask입니다. Gravitask를 쓰고 있었다면 앱에서 업데이트하면 됩니다. 1.1.0부터 이름이 바뀌며 할 일, 설정, 캘린더, 자동 실행이 그대로 이어집니다.

> GravityDue was originally developed under the name Gravitask and renamed before its Microsoft Store release.
