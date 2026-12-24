# Microsoft Store용 MSIX

Microsoft Store에 올릴 MSIX를 만들고 시험하는 방법과, 스토어 버전에서 달라지는 점을 정리했습니다. 1.1.0은 2026년 12월 24일에 [Microsoft Store](https://apps.microsoft.com/detail/9P6PJJL1ZNDD)에 공개됐습니다. GitHub에서 배포하는 NSIS 설치 파일은 [배포 문서](release.md)에 있습니다.

스토어에 올린 MSIX는 Microsoft가 서명하므로 인증서를 살 필요가 없습니다. EXE나 MSI로 제출하면 직접 서명해야 합니다.

## 패키지 만들기

Windows SDK의 `makeappx.exe`가 필요합니다. Visual Studio Build Tools와 함께 설치되는 경우가 많습니다. [winapp CLI](https://learn.microsoft.com/en-us/windows/apps/dev-tools/winapp-cli/guides/tauri)는 쓰지 않습니다.

### 시험용

```powershell
npm run msix:test
```

`src-tauri/target/msix/test`에 패키지가 생깁니다. 앱 식별자가 `io.github.minstaar.gravitydue.msixtest`라서 쓰던 설치본과 할 일이나 실행 상태가 섞이지 않습니다. 시험 패키지는 웹뷰 디버그 포트(9333)를 열어 두므로 배포하지 마세요.

서명이 없어도 Windows 11의 **관리자 PowerShell**에서 설치할 수 있습니다. 인증서를 등록하거나 개발자 모드를 켤 필요가 없습니다.

```powershell
Add-AppxPackage -AllowUnsigned (Get-Item src-tauri\target\msix\test\*.msix).FullName
```

시작 메뉴에서 `GravityDue Test`를 실행합니다. 지울 때는 다음 명령을 씁니다.

```powershell
Get-AppxPackage minstaar.GravityDue.Test | Remove-AppxPackage
```

다른 MSIX 앱(예: Claude 데스크톱)의 터미널에서 확인할 때는 주의하세요. 그 터미널에서 보이는 `%APPDATA%`와 레지스트리는 그 앱의 전용 사본일 수 있습니다.

### 제출용

파트너 센터에서 앱 이름을 예약한 뒤 **제품 ID** 화면의 값을 그대로 넣습니다. 대소문자와 띄어쓰기까지 같아야 합니다. GravityDue의 스토어 ID는 `9P6PJJL1ZNDD`입니다.

```powershell
$env:MSIX_IDENTITY_NAME = 'minstar.GravityDue'
$env:MSIX_PUBLISHER = 'CN=F3012653-E063-4D6C-8F82-3541F0288C4E'
$env:MSIX_PUBLISHER_DISPLAY_NAME = 'minstar'
npm run msix
```

`src-tauri/target/msix/store`에 서명 없는 패키지가 생깁니다. 서명은 스토어가 합니다.

패키지 버전은 `package.json`의 버전 뒤에 `.0`을 붙인 값입니다. `1.0.0`은 `1.0.0.0`, `1.0.1`은 `1.0.1.0`이 됩니다. 넷째 자리는 스토어가 쓰므로 0으로 둡니다.

스토어는 첫 자리가 0인 버전을 받지 않습니다. 그래서 v0.9.0은 GitHub에서만 공개하고, **스토어에는 1.1.0을 처음으로 제출했습니다.** 0.x에서 `npm run msix`를 실행하면 빌드하기 전에 멈춥니다. Windows는 0.x 패키지도 설치하므로 `npm run msix:test`는 0.x에서도 쓸 수 있습니다.

## 스토어 버전에서 달라지는 점

실행 파일은 NSIS 설치본과 같은 코드입니다. 실행 파일이 자기 MSIX 패키지 폴더 안에서 실행됐을 때만 [packaged.rs](../src-tauri/src/packaged.rs)의 동작으로 바뀝니다.

| 항목 | NSIS 설치본 | 스토어 버전 | 바꾼 이유 |
| --- | --- | --- | --- |
| 자동 실행 | HKCU의 `Run` 값 | 매니페스트의 `StartupTask` | 패키지 앱이 HKCU에 쓴 값은 전용 레지스트리로 들어가 Windows가 읽지 못합니다. 설정에는 켜졌다고 나오는데 실행되지 않습니다. |
| 업데이트 | 6시간마다 GitHub 확인 | 업데이터를 붙이지 않음 | 스토어가 업데이트합니다. 설정의 업데이트 줄에는 안내 문구만 나옵니다. |
| 알림 | 알림 플러그인 | Windows 알림 API | 플러그인은 설치본의 앱 ID로 보내는데, 패키지 앱에서는 오류 없이 사라집니다. |

### 권한 선언

매니페스트에는 `runFullTrust`만 적습니다. 1.1.0에 있던 `internetClient`는 1.1.1에서 뺐습니다. AppContainer에서 실행되는 앱에 필요한 선언인데, 이 앱은 완전 신뢰로 실행됩니다. 두 가지 시험 패키지로 비교했을 때 캘린더 등록과 동기화, 접속하는 서버, WACK 결과가 같았습니다.

### 자동 실행을 다시 켤 수 없는 경우

사용자가 작업 관리자나 Windows 설정에서 끈 자동 실행은 앱이 다시 켤 수 없습니다. 이때는 스위치가 꺼진 상태로 돌아가고 Windows 설정에서 켜라는 안내가 나옵니다.

## 저장 위치와 갈아타기

패키지 앱은 `%APPDATA%`와 패키지 전용 폴더를 겹쳐서 봅니다. 어느 쪽을 쓰는지는 앱의 데이터 폴더(`io.github.minstaar.gravitydue`)가 어디에 있느냐로 갈립니다. Windows 11(빌드 26300)에서 확인한 동작은 다음과 같습니다.

| 데이터 폴더가 있는 곳 | 있던 파일 | 새로 만드는 파일 |
| --- | --- | --- |
| `%APPDATA%`에만 | 그 자리에서 읽고 고침 | `%APPDATA%`에 생김 |
| 어디에도 없음 | | 전용 폴더에 데이터 폴더부터 새로 생김 |
| 양쪽 모두 | 이름이 같으면 전용 폴더의 파일을 읽음 | 전용 폴더에 생김 |

위의 두 줄은 GravityDue 시험 패키지로, 마지막 줄은 다른 패키지 앱 안에서 시험 폴더로 확인했습니다.

[Microsoft 문서](https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-behind-the-scenes)는 새로 만드는 파일이 모두 전용 폴더로 간다고 설명합니다. 첫 줄의 결과는 이 설명과 다르므로 다른 Windows 버전에서는 달라질 수 있습니다. 그래도 있던 파일을 그대로 쓴다는 점은 문서와 같습니다(Windows 10 1903부터).

GravityDue에서는 이렇게 됩니다.

| 상황 | 할 일이 저장되는 곳 | 스토어 앱을 지우면 |
| --- | --- | --- |
| GravityDue 설치본을 쓰던 PC | 원래의 `%APPDATA%\io.github.minstaar.gravitydue` | 남음 |
| Gravitask 1.0.x를 쓰던 PC | 패키지 전용 폴더. 처음 켤 때 예전 폴더에서 복사 | 함께 지워짐. 예전 폴더는 남음 |
| 처음 설치한 PC | `%LOCALAPPDATA%\Packages\<패키지>\LocalCache\Roaming` | 함께 지워짐 |

GitHub 설치본 1.1.0에서 스토어 버전 1.1.0으로 옮기는 과정을 가상 머신(Windows 11 ARM64, Windows Server 2025 x64)에서 합성 데이터로 시험했습니다(2026-12-24). **가져오기 기능 없이도 이어집니다.**

| 항목 | 스토어 버전을 처음 켰을 때 | 설치본을 제거한 뒤 | 제거할 때 데이터 삭제를 고르면 |
| --- | --- | --- | --- |
| 할 일, 완료 기록, 설정 | 이어짐 | 그대로 | 지워짐. 백업 파일로 되찾음 |
| 캘린더 연결 | 이어지고 동기화됨 | 그대로 | 끊김. 주소를 다시 등록해야 함 |
| 자동 실행 | 꺼짐 | 설치본의 `Run` 값이 지워짐 | 왼쪽과 같음 |
| 자격 증명 관리자의 캘린더 주소 | 함께 씀 | 남음 | 남음. 연결을 끊고 제거해야 지워짐 |

남는 위험은 세 가지입니다. 모두 `설정 → 백업`에서 미리 내보낸 파일이 있으면 되찾을 수 있습니다.

1. **설치본을 지울 때 "앱 데이터 삭제"를 고르면 할 일이 지워집니다.** 스토어 버전이 같은 폴더를 쓰기 때문입니다. 스토어 설명과 릴리스 안내에 이 선택을 끄라고 적어야 합니다. 제거 창에는 "애플리케이션 데이터 삭제하기"로 나옵니다.
2. **스토어 버전을 먼저 쓴 PC에 설치본을 나중에 깔면 할 일이 둘로 갈라집니다.** 설치본은 패키지 전용 폴더를 볼 수 없습니다. 한쪽에서 내보내 다른 쪽에서 가져오면 합쳐집니다.
3. **Gravitask 1.0.x를 켜 둔 채 스토어 버전을 켜면 위젯이 둘 뜹니다.** 식별자가 달라 서로를 알아보지 못합니다. 복사한 뒤에 예전 위젯에 적은 할 일은 넘어오지 않으므로 Gravitask를 먼저 종료해야 합니다.

갈아타는 순서는 다음과 같습니다. [README](../README.md#설치)에도 같은 순서를 적었습니다.

1. 설치본의 `설정 → 백업`에서 할 일을 내보내 둡니다.
2. 설치본을 종료하고 스토어 버전을 설치해 할 일이 보이는지 확인한 뒤 종료합니다. GravityDue 설치본이 켜져 있으면 스토어 버전은 새로 뜨지 않고 켜져 있던 위젯만 앞으로 나옵니다.
3. "앱 데이터 삭제"를 끈 채로 설치본을 제거합니다. 설치본의 자동 실행 값도 이때 지워집니다.
4. 스토어 버전의 설정에서 자동 실행을 다시 켭니다.

처음부터 스토어 버전만 쓴 사람은 앱을 지우면 할 일도 함께 지워집니다. 스토어 설명에 지우기 전에 내보내라고 적어야 합니다.

`unvirtualizedResources`로 가상화를 끄는 방법은 권하지 않습니다. 언제나 진짜 `%APPDATA%`를 쓰게 되지만 제한된 기능이라 스토어 심사에서 사유를 따로 승인받아야 합니다.

## 확인 결과

2026년 12월 22일 Windows 11(빌드 26300)에서 서명 없는 시험 패키지로 확인했습니다. 처음에는 0.8.1 코드로 확인했고, 저장 방식을 바꾼 1.0.0에서 설치, 첫 실행, 다시 실행, 기존 할 일 이어받기, 자동 실행 켜기와 끄기, 알림 보내기를 다시 확인했습니다. 이름과 식별자를 바꾼 1.1.0에서는 12월 23일에 설치, 할 일 이어받기, 자동 실행, 알림, WACK을 다시 확인했습니다. 12월 24일에는 스토어에 공개된 1.1.0을 가상 머신(Windows 11 ARM64, Windows Server 2025 x64)에 설치해 확인했고, 1.1.1 시험 패키지로 캘린더 동기화와 WACK을 다시 확인했습니다.

| 항목 | 결과 | 확인한 방법 |
| --- | --- | --- |
| 설치, 실행, 제거 | 됨 | 관리자 PowerShell에서 설치하고 시작 메뉴 경로로 실행 |
| 자동 실행 켜기, 끄기 | 됨 | Windows에 기록된 작업 상태가 바뀜 |
| 사용자가 Windows에서 끈 경우의 안내 | 됨 | 작업 상태 값을 직접 바꿔 재현 |
| 로그인할 때 실제로 실행되는지 | 됨 | 가상 머신(Windows Server 2025 x64)의 표준 사용자 계정에서 로그아웃한 뒤 다시 로그인해 확인. 켜 두면 실행되고 끄면 실행되지 않음. Windows 11에서는 확인하지 못함 |
| 업데이트 숨김 | 됨 | 업데이트 명령이 거절되고 플러그인이 없음 |
| 기존 할 일 이어받기 | 됨 | Gravitask 폴더에 데이터를 미리 만들어 확인. 1.1.0이 처음 켜질 때 전용 폴더로 복사했고 원본은 남음. GravityDue 설치본에서 옮기는 과정은 위에 따로 적음 |
| 알림 | 됨 | 알림 센터 기록에 남음. 같은 때 플러그인으로 보낸 알림은 남지 않음 |
| 알림을 눌렀을 때 | **확인 못 함** | |
| 캘린더 주소 저장, 삭제 | 됨 | 패키지 밖에서도 같은 자격 증명이 보임 |
| 캘린더 동기화 | 됨 | 공개된 구글 휴일 캘린더로 등록, 다시 동기화, 다시 실행, 연결 해제를 확인. 1.1.1에서 `internetClient` 없이도 같음 |
| 창 순서 | 됨 | 바탕화면 바로 위에 있음 |
| Win+D를 눌렀을 때 | 1.1.1에서 됨 | 1.1.0까지는 다른 창이 앞에 있는 채로 켜지면 가려짐. 같은 상황을 가상 머신 두 곳에서 5번씩 재현해, 수정 전에는 모두 가려지고 수정 후에는 모두 보이는 것을 확인 |
| 전역 단축키 등록 | 됨 | 다른 조합으로 등록하고, 다른 프로세스가 그 조합을 못 쓰는 것을 확인 |
| 단축키를 눌렀을 때 | 됨 | 가상 머신에서 `Ctrl` + `Alt` + `G`로 위젯이 앞에 나오고 바로 입력됨 |
| 트레이 아이콘 | 됨 | Windows의 알림 영역 목록에 등록됨. 설치본에서 메뉴의 `종료`로 앱이 꺼지는 것을 확인 |
| 두 번 실행 | 됨 | 프로세스가 하나로 유지됨 |
| 설치본이 켜진 채 스토어 버전 실행 | 새로 뜨지 않음 | 패키지 밖에서 먼저 띄운 같은 앱만 남음 |
| 패키지 밖에서의 동작 | 그대로임 | 같은 코드를 일반 프로그램으로 띄우면 업데이트를 GitHub에서 확인함. NSIS 설치 파일도 만들어짐(설치는 해 보지 않음) |
| 패키지 업데이트 | 앱을 닫으면 됨 | 0.9.0.0에서 1.0.0.0으로 직접 올렸고 할 일이 남음. 앱이 켜져 있으면 설치가 거절됨 |
| 스토어가 켜져 있는 앱을 업데이트하는 방식 | **확인 못 함** | 늘 켜 두는 위젯이라 업데이트가 늦어질 수 있음 |
| 앱 인증 키트(WACK) | 통과 | 1.1.0 제출용 패키지와 1.1.1 시험 패키지 모두 전체 판정은 통과. 선택 항목인 "차단된 실행 파일"은 실패함. 프로그램을 실행하는 Windows API(`CreateProcessW`, `ShellExecuteW`)를 참조하고, Rust 표준 라이브러리에 `cmd.exe` 문자열이 들어 있기 때문임. Windows S 모드에만 관계가 있음. 설치한 시험 패키지로 검사하면 DPI 경고가 나오는데, 매니페스트에 적지 않아서이고 실행 중에는 Per-Monitor V2로 동작함 |
| Windows 10 | **확인 못 함** | |

GitHub 설치 파일은 릴리스 초안의 실제 1.1.0으로 깨끗한 Windows Server 2025 가상 머신에서 확인했습니다(2026-12-23). 1.0.0에서 올릴 때 할 일, 바로가기, 자동 실행이 이어지고 옛 프로그램이 지워지며, 새 설치와 제거도 정상입니다.

## 남은 일

- WebView2가 없는 PC에서는 앱이 뜨지 않습니다. NSIS 설치 파일은 WebView2를 받아 설치하지만 MSIX는 하지 않습니다. Windows 11에는 들어 있으므로 Windows 10에서 확인이 필요합니다.
- 위의 "확인 못 함" 항목을 실제 PC에서 확인합니다.

## 제출 화면에 넣을 내용

개인정보처리방침 주소는 `https://github.com/minstaar/gravitydue/blob/main/PRIVACY.md`입니다.

제품 선언의 "Windows는 이 제품의 데이터를 OneDrive로의 자동 백업에 포함할 수 있습니다"는 기본값대로 켜 둡니다. 사용자가 Windows에서 고르는 기능이라 앱에서 막을 이유가 없습니다. 다만 스토어 버전을 처음 설치한 PC의 할 일은 `LocalCache`에 저장되고, [이 폴더는 Windows의 백업과 복원에서 빠집니다](https://learn.microsoft.com/en-us/uwp/api/windows.storage.applicationdata.localcachefolder). 그래서 설명 어디에도 OneDrive로 백업되거나 복원된다고 쓰지 않습니다.

### 설명

```text
할 일과 마감을 바탕화면에서 한눈에!

GravityDue는 할 일과 캘린더 일정을 한곳에서 관리하는 바탕화면 위젯입니다.
마감이 가까운 일일수록 중력에 끌리듯 아래쪽으로 내려와 급한 일부터 쉽게 확인할 수 있습니다.
과제, 업무, 약속까지 잊지 말고 챙겨 보세요.

[주요 기능]
- 간편한 할 일 등록: "보고서 내일 오후 6시"처럼 입력하면 날짜와 시간이 자동으로 설정됩니다.
- 반복 설정: "매주 월수금 운동", "매월 1일 월세"처럼 반복되는 일도 한 번에 등록할 수 있습니다.
- 주제별 관리: 업무, 학업, 생활 등 원하는 주제로 나누어 관리할 수 있습니다.
- 캘린더 연동: 구글 캘린더와 애플 캘린더의 일정을 함께 볼 수 있습니다.
- 마감 알림: 마감 24시간 전과 1시간 전에 알려 드립니다.
- 바탕화면 위젯: 다른 창을 가리지 않으며, 단축키(Ctrl+Alt+G)로 바로 열 수 있습니다.
- 백업: 할 일을 파일로 저장하고 다른 PC에서 불러올 수 있습니다.

회원가입 없이 무료로 사용할 수 있으며, 할 일은 내 PC에 저장됩니다. 개발자는 사용자의 할 일 데이터를 수집하지 않습니다.

[주의사항]
- 앱을 삭제하면 등록한 할 일도 함께 삭제될 수 있습니다. 삭제하기 전에 [설정 > 백업]에서 할 일을 내보내 주세요.
- 캘린더를 연동하려면 [설정 > 캘린더 연동]에 캘린더 주소를 등록해 주세요. 일정 수정은 원래 쓰던 캘린더에서 할 수 있습니다.

Feel the gravity of your deadlines.
```

### 간단한 설명

> 할 일과 마감을 한눈에! 바탕화면에서 간편하게 관리하는 할 일 위젯입니다. 구글·애플 캘린더 연동과 마감 알림을 지원합니다.

### 키워드

위젯, 투두, todo, 캘린더 위젯, 일정 관리 도구, 할 일 관리, 마감 알림

### runFullTrust가 필요한 이유

> GravityDue is a Win32 desktop widget. It keeps its window just above the desktop, and uses a notification area icon and a global keyboard shortcut. These features require full trust.

### 심사 담당자에게 남길 말

> No account is required. The widget appears on the desktop behind other windows. If you cannot see it, press Ctrl+Alt+G or use the GravityDue icon in the notification area.

## 참고 문서

- [패키지 앱의 파일과 레지스트리 동작](https://learn.microsoft.com/en-us/windows/msix/desktop/desktop-to-uwp-behind-the-scenes)
- [StartupTask](https://learn.microsoft.com/en-us/uwp/api/windows.applicationmodel.startuptask)
- [서명 없는 패키지 설치](https://learn.microsoft.com/en-us/windows/msix/package/unsigned-package)
- [스토어 패키지 요구 사항](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/app-package-requirements)
- [스토어 정책](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies)
