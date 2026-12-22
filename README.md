<div align="center">

# GravityDue

**Feel the gravity of your deadlines.**

마감이 가까운 일일수록 아래로 내려오는 Windows 바탕화면 할 일 위젯

[![Windows용 다운로드](https://img.shields.io/badge/Windows%EC%9A%A9_%EB%8B%A4%EC%9A%B4%EB%A1%9C%EB%93%9C-23807a?style=for-the-badge)](https://github.com/minstaar/gravitydue/releases/latest)

[![최신 릴리스](https://img.shields.io/github/v/release/minstaar/gravitydue?label=release&color=23807a)](https://github.com/minstaar/gravitydue/releases/latest)
[![검사](https://github.com/minstaar/gravitydue/actions/workflows/check.yml/badge.svg?branch=main)](https://github.com/minstaar/gravitydue/actions/workflows/check.yml)
[![MIT 라이선스](https://img.shields.io/github/license/minstaar/gravitydue?color=23807a)](LICENSE)

<!-- Microsoft Store 승인 뒤 이 주석을 풀어 공식 배지를 보여 줍니다.
<a href="https://apps.microsoft.com/detail/9P6PJJL1ZNDD"><img src="https://get.microsoft.com/images/ko%20dark.svg" width="180" alt="Microsoft Store에서 다운로드"></a>
-->

[설치](#설치) · [사용법](#사용법) · [구조](#구조) · [변경 내역](CHANGELOG.md)

![마감이 급한 일을 한눈에 보여 주는 GravityDue 위젯](docs/hero.png)

</div>

> GravityDue was originally developed under the name Gravitask and renamed before its Microsoft Store release.

## 마감이 카드를 끌어내립니다

![시간이 지나면서 할 일 카드가 24h 선을 넘어 DUE 선으로 내려오고, 기한이 지난 카드를 완료하는 모습](docs/demo.gif)

GravityDue에서는 카드의 위치가 곧 남은 시간입니다. 목록을 읽지 않아도 가장 아래에 있는 카드부터 처리하면 됩니다.

| 카드의 위치 | 뜻 |
| --- | --- |
| `24h` 선 위 | 마감까지 하루 넘게 남았습니다. 가까운 일이 아래에 놓입니다. |
| `24h`와 `DUE` 사이 | 24시간 안에 끝내야 합니다. 시간이 지나는 만큼 내려옵니다. |
| `DUE` 선 아래 | 기한이 지났습니다. |

업무, 학업, 생활처럼 주제를 나눠도 모두 같은 시간축을 씁니다. 그래서 다른 주제의 일끼리도 무엇이 먼저인지 바로 비교할 수 있습니다.

## 왜 만들었나요

할 일 목록은 적은 순서나 날짜 글자로 마감을 보여 줍니다. 급한 일을 찾으려면 앱을 열고 날짜를 하나씩 비교해야 합니다. 과제와 업무, 약속이 서로 다른 목록에 있으면 비교하기가 더 어렵습니다.

GravityDue는 그 비교를 화면의 위치로 바꿨습니다. 앱을 따로 열지 않아도 바탕화면에서 남은 시간이 보이도록 만들었습니다.

## 주요 기능

- **한 줄 입력:** `보고서 내일 오후 6시`처럼 적으면 날짜와 시각을 알아서 나눕니다.
- **반복 일정:** `매주 월수금 운동`, `매월 1일 월세`도 한 줄로 등록합니다.
- **캘린더 연동:** Google 캘린더와 iCloud 캘린더의 일정을 할 일과 함께 봅니다.
- **마감 알림:** 마감 24시간 전과 1시간 전에 알려 줍니다.
- **바탕화면 위젯:** 다른 창을 가리지 않고, `Ctrl` + `Alt` + `G`로 바로 불러옵니다.
- **백업:** 할 일을 파일로 저장하고 다른 PC에서 불러옵니다.

회원 가입이 없고, 할 일은 내 PC에만 저장합니다. [개인정보처리방침](PRIVACY.md)

## 설치

Windows 10·11 64비트(x64)에서 사용할 수 있습니다.

1. [최신 릴리스](https://github.com/minstaar/gravitydue/releases/latest)를 엽니다.
2. `Assets`에서 이름이 `x64-setup.exe`로 끝나는 파일을 받아 실행합니다.

설치 파일에 Windows 코드 서명이 없어 SmartScreen 경고가 표시될 수 있습니다. 새 버전은 앱의 `설정`에서 확인하고 설치합니다.

**Gravitask를 쓰고 있었다면** 앱에서 업데이트하면 됩니다. 1.1.0부터 이름이 GravityDue로 바뀌며 할 일, 설정, 캘린더, 자동 실행이 그대로 이어집니다.

## 사용법

입력칸에 `서류 제출 내일 오후 6시`를 적고 `Enter`를 누르세요. 인식한 날짜와 시각은 입력칸 아래에서 확인하고 바꿀 수 있습니다.

| 작업 | 조작 |
| --- | --- |
| 할 일 완료 | 카드 왼쪽의 동그라미를 클릭합니다. |
| 수정 또는 삭제 | 카드를 마우스 오른쪽 버튼으로 클릭합니다. |
| 완료, 삭제, 건너뛰기 되돌리기 | 위젯에서 `Ctrl` + `Z`를 누릅니다. |
| 위젯을 앞으로 가져오기 | `Ctrl` + `Alt` + `G`를 누르거나 Windows 알림 영역의 GravityDue 아이콘을 사용합니다. |
| 한 화면에 보이는 주제 수 조절 | 왼쪽이나 오른쪽 가장자리를 좌우로 끕니다. 6개까지 펼칠 수 있습니다. |
| 표시 영역의 높이 조절 | 아래쪽 가장자리를 위아래로 끕니다. |

마감 알림과 자동 실행은 `설정`에서 켜고 끕니다.

<details>
<summary><b>반복 일정과 캘린더</b></summary>

- 반복 일정은 다음 회차만 카드로 표시됩니다. 이번 회차만 넘기려면 카드 메뉴에서 `이번만 건너뛰기`를 선택하세요.
- Google 캘린더나 iCloud 캘린더의 iCal(ICS) 주소는 `설정 → 캘린더 연동`에 추가하세요. 일정의 제목이나 시각은 원본 캘린더에서 수정합니다. 위젯에서 누른 완료는 GravityDue 안에만 기록됩니다.

</details>

<details>
<summary><b>백업과 PC 옮기기</b></summary>

`설정 → 백업`에서 할 일, 주제, 완료 기록, 알림 설정을 파일 하나로 내보냅니다. 파일은 다운로드 폴더에 저장됩니다. 가져올 때는 지금 있는 할 일을 그대로 두고 파일에만 있는 항목을 추가합니다. 캘린더 주소는 파일에 넣지 않으므로 옮긴 PC에서 다시 연결하세요.

</details>

## 구조

| 영역 | 기술 |
| --- | --- |
| 위젯 화면 | Svelte 5, TypeScript |
| 창, 저장, 캘린더, 알림 | Rust, Tauri 2 |
| 배포 | GitHub Actions, NSIS, MSIX |

```mermaid
flowchart LR
  subgraph UI["화면 · Svelte"]
    P["한국어 입력 해석"] --> S["할 일 상태"]
    S --> L["마감 위치 계산"] --> C["카드"]
  end
  subgraph Core["앱 · Rust"]
    F["파일 저장과 복구"]
    I["캘린더 가져오기"]
    W["바탕화면 창 유지"]
  end
  S <--> F
  I --> S
  G["Google · iCloud"] --> I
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

## 라이선스

[MIT](LICENSE)
