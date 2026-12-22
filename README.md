# GravityDue

*Feel the gravity of your deadlines.*

> GravityDue was originally developed under the name Gravitask and renamed before its Microsoft Store release.

**Windows 바탕화면에서 할 일과 마감을 한눈에 보는 위젯입니다.** 업무, 학업, 생활처럼 주제를 나눠도 같은 시간축에서 마감 순서를 볼 수 있습니다. 마감이 가까운 카드는 `DUE` 선에 가까워지고, 기한이 지나면 선 아래에 표시됩니다.

[**Windows용 다운로드**](https://github.com/minstaar/gravitydue/releases/latest) · [사용법](#사용법) · [변경 내역](CHANGELOG.md)

![업무·학업·생활로 나눈 GravityDue 할 일과 24시간 마감 눈금](docs/readme-screenshot.png)

## 설치

Windows 10·11 64비트(x64)에서 사용할 수 있습니다. [최신 릴리스](https://github.com/minstaar/gravitydue/releases/latest)의 `Assets`에서 `GravityDue_<버전>_x64-setup.exe`를 받아 실행하세요. 설치 파일에 Windows 코드 서명이 없어 SmartScreen 경고가 표시될 수 있습니다.

## 사용법

입력칸에 `서류 제출 내일 오후 6시`를 적고 `Enter`를 누르세요. 앱이 제목과 마감을 나눠 입력합니다. 인식한 날짜와 시각은 입력칸 아래에서 확인하고 바꿀 수 있습니다.

| 작업 | 조작 |
| --- | --- |
| 할 일 완료 | 카드 왼쪽의 동그라미를 클릭합니다. |
| 수정 또는 삭제 | 카드를 마우스 오른쪽 버튼으로 클릭합니다. |
| 완료, 삭제, 건너뛰기 되돌리기 | 위젯에서 `Ctrl` + `Z`를 누릅니다. |
| 위젯을 앞으로 가져오기 | `Ctrl` + `Alt` + `G`를 누르거나 Windows 알림 영역의 GravityDue 아이콘을 사용합니다. |
| 한 화면에 보이는 주제 수 조절 | 왼쪽이나 오른쪽 가장자리를 좌우로 끕니다. 한 화면에 6개까지 펼칠 수 있습니다. macOS에서는 오른쪽만 됩니다. |
| 표시 영역의 높이 조절 | 아래쪽 가장자리를 위아래로 끕니다. |

마감 알림과 자동 실행은 `설정`에서 켜고 끌 수 있습니다. 새 버전도 같은 곳에서 확인할 수 있습니다.

### 반복 일정과 캘린더

- `매주 월수금 운동`이나 `매월 1일 월세`처럼 적으면 다음 회차가 카드로 표시됩니다. 이번 회차만 넘기려면 카드 메뉴에서 `이번만 건너뛰기`를 선택하세요.
- Google 캘린더나 iCloud 캘린더의 iCal(ICS) 주소는 `설정 → 캘린더 연동`에 추가하세요. 일정의 제목이나 시각을 바꾸려면 원본 캘린더에서 수정합니다. 위젯에서 누른 완료는 GravityDue 안에 기록됩니다.

### 백업과 PC 옮기기

`설정 → 백업`에서 할 일, 주제, 완료 기록, 알림 설정을 파일 하나로 내보냅니다. 파일은 다운로드 폴더에 저장됩니다. 가져올 때는 지금 있는 할 일을 그대로 두고 파일에만 있는 항목을 추가합니다. 캘린더 주소는 파일에 넣지 않으므로 옮긴 PC에서 다시 연결하세요.

## 개발

Tauri 2와 Rust로 Windows 창과 저장·캘린더 처리를 구현하고, Svelte 5와 TypeScript로 위젯 화면을 만들었습니다. 기술 결정은 [설계 노트](DESIGN.md), 설치 파일을 만드는 과정은 [배포 문서](docs/release.md)에 정리했습니다.

<details>
<summary>개발 환경에서 실행하기</summary>

Node.js 22 LTS의 최신 패치를 사용하세요. Windows 위젯을 실행하려면 Rust, Microsoft C++ Build Tools, WebView2가 필요합니다. [Tauri 개발 환경 안내](https://v2.tauri.app/start/prerequisites/)

```powershell
npm ci
npm run tauri dev
```

`npm run dev`는 브라우저에서 화면을 미리 볼 때 씁니다. `npm run check`는 타입을 확인하고, `npm test`는 입력 파싱, 마감 표시, 카드 배치, 반복 규칙, 백업 파일을 검사합니다.

</details>

## 라이선스

[MIT](LICENSE)
