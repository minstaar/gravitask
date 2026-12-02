# Gravitask

Gravitask는 **Windows 바탕화면에서 할 일과 마감을 확인하는 위젯**입니다. 업무·학업·생활처럼 주제를 나눠도 같은 시간축에서 마감을 볼 수 있습니다. 마감이 가까울수록 카드가 아래로 내려가고, 마감이 지난 할 일은 `DUE` 선 아래에 표시됩니다.

[**Windows용 다운로드**](https://github.com/minstaar/gravitask/releases/latest) · [사용법](#사용법)

![업무·학업·생활로 나눈 Gravitask 할 일 카드와 마감 시간축](./docs/readme-screenshot.png)

## 설치

Windows 10·11 64비트(x64)에서 사용할 수 있습니다. [최신 릴리스](https://github.com/minstaar/gravitask/releases/latest)의 `Assets`에서 `Gravitask_<버전>_x64-setup.exe`를 받아 실행하세요.

현재 설치 파일에는 코드 서명이 없어 실행할 때 Windows SmartScreen 경고가 표시될 수 있습니다.

## 사용법

입력칸에 `서류 제출 내일 오후 6시`를 적고 `Enter`를 누르세요. `서류 제출`이 제목으로, 내일 오후 6시가 마감으로 들어갑니다. 입력칸 아래에서 마감 날짜와 시간을 확인하고 바꿀 수 있습니다.

| 작업 | 조작 |
| --- | --- |
| 완료 | 카드 왼쪽의 동그라미 클릭 |
| 수정 또는 삭제 | 카드를 마우스 오른쪽 버튼으로 클릭 |
| 완료나 삭제 되돌리기 | `Ctrl` + `Z` |
| 위젯을 앞으로 가져오기 | `Ctrl` + `Alt` + `G` |

위젯은 바탕화면에 놓입니다. 다른 창에 가려졌을 때는 단축키나 Windows 알림 영역의 Gravitask 아이콘으로 다시 열 수 있습니다. 마감 알림, 자동 시작, 업데이트는 위젯의 `설정`에서 관리할 수 있습니다.

## 반복 일정과 캘린더

- **반복 일정**은 `매주 월수금 운동`이나 `매월 1일 월세`처럼 입력하세요. 다음 회차만 카드에 표시됩니다. 이번 회차를 건너뛰려면 카드 메뉴에서 `이번 회차 건너뛰기`를 선택하세요.
- **캘린더**는 `설정`에 Google 캘린더 또는 iCloud 캘린더의 iCal(ICS) 주소를 등록하세요. 구독한 일정은 위젯에서 확인할 수 있고, 수정·삭제는 원래 캘린더에서 할 수 있습니다.

## 개발

Tauri 2, Rust, Svelte 5, TypeScript로 만들었습니다. 시간축 배치, 한국어 입력 처리, Windows 바탕화면 창 동작은 [설계 노트](./DESIGN.md)와 [입력 파서](./src/lib/parseInput.ts)에서 확인할 수 있습니다.

<details>
<summary>개발 환경에서 실행하기</summary>

Node.js 22를 사용합니다. Windows에서 실제 위젯을 실행하려면 Rust 툴체인도 필요합니다.

```sh
npm ci
npm run tauri dev
```

`npm run dev`로 브라우저에서 화면을 확인할 수 있습니다. `npm run check`는 타입 검사, `npm test`는 파싱·표시·배치·반복 테스트를 실행합니다.

</details>

## 라이선스

[MIT](./LICENSE)
