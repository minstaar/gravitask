# GravityDue 배포

사용자는 [GitHub 최신 릴리스](https://github.com/minstaar/gravitydue/releases/latest)에서 Windows x64 설치 파일을 받을 수 있습니다. 이 문서는 설치 파일을 만들고 게시하는 작업을 설명합니다.

## 릴리스 초안 만들기

1. 버전을 올리기 전에 `npm test`와 `npm run check`를 실행합니다. 버전 변경 사항은 [CHANGELOG.md](../CHANGELOG.md)에 기록합니다. 릴리스를 게시하기 전에는 주소가 열리지 않으므로 제목에 링크를 걸지 않습니다.
2. 릴리스할 변경을 커밋한 뒤 `npm version patch`로 버전 커밋과 태그를 만듭니다. Tauri는 `package.json`의 버전을 읽습니다.
3. `git push --follow-tags`로 커밋과 태그를 올립니다. `v`로 시작하는 태그를 푸시하면 [릴리스 워크플로](../.github/workflows/release.yml)가 Windows x64 NSIS 설치 파일과 업데이트 자료를 빌드해 GitHub에 **릴리스 초안**을 만듭니다.
4. 초안에서 버전과 설치 파일을 확인합니다. `GravityDue_<버전>_x64-setup.exe`, 설치 파일의 `.sig`, `latest.json`이 올라가면 변경 사항을 릴리스 본문에 적고 게시합니다. 게시한 뒤 CHANGELOG의 버전 제목에 릴리스 링크를 겁니다.

[검사 워크플로](../.github/workflows/check.yml)는 `main` 푸시와 PR에서 프런트엔드 테스트와 Windows·macOS Rust 컴파일을 검사합니다. 공개 설치 파일은 Windows에서 빌드합니다.

## 이전 이름 Gravitask

1.0.x까지 앱 이름은 Gravitask였습니다. 1.1.0부터 식별자와 저장 위치까지 모두 GravityDue로 바꾸고, 쓰던 것은 다음과 같이 옮깁니다.

| 옮기는 것 | 방법 | 원본 |
| --- | --- | --- |
| 할 일, 설정, 완료 기록, 창 위치 | 새 버전이 처음 켜질 때 `%APPDATA%\io.github.minstaar.gravitask`에서 `…\io.github.minstaar.gravitydue`로 복사합니다([migrate.rs](../src-tauri/src/migrate.rs)). | 남김 |
| 캘린더 주소 | 처음 동기화할 때 자격 증명 `gravitask-calendar`에서 `gravitydue-calendar`로 복사합니다([ics.rs](../src-tauri/src/ics.rs)). | 연결을 해제할 때 함께 지움 |
| 백업 파일 | `gravitask-backup` 형식도 읽습니다. 새로 내보낸 파일은 `gravitydue-backup`입니다. | |
| 설치 폴더, 바로가기, 자동 실행 | 설치 프로그램이 새 이름으로 바꾸고 옛 프로그램을 지웁니다([설치 훅](../src-tauri/windows/hooks.nsh)). | 지움 |

할 일을 복사하지 못하면 만들던 사본을 지우고 안내를 띄운 뒤 종료합니다. 원본은 그대로이고, 다시 켜면 다시 복사합니다. 옮긴 뒤에는 예전 폴더를 읽지 않습니다. 예전 폴더는 제거할 때 "앱 데이터 삭제"를 고르면 함께 지워집니다.

1.0.x는 `github.com/minstaar/gravitask`에서 업데이트를 확인하고 GitHub가 새 저장소로 넘겨 줍니다. **`minstaar/gravitask`라는 이름의 저장소를 새로 만들면 이 연결이 끊깁니다.**

## 업데이트 서명과 Windows 코드 서명

GitHub Actions에서 `TAURI_SIGNING_PRIVATE_KEY`와 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`를 사용해 업데이트 파일에 서명합니다. 설치된 앱은 설정에 들어 있는 공개 키로 업데이트 서명을 확인합니다. 같은 키로 다음 업데이트에 서명할 수 있도록 개인 키를 보관해야 합니다.

설치 파일에 적용하는 Windows 코드 서명은 별도입니다. 현재 배포 파일은 Windows 코드 서명 없이 제공하므로 SmartScreen 경고가 표시될 수 있습니다.

## WinGet

[WinGet 등록 문서](../winget/README.md)에 최초 등록 PR과 후속 버전 제출 절차를 정리했습니다. 앱에서 업데이트를 확인하면 GitHub Releases에 게시된 `latest.json`을 사용합니다.

## Microsoft Store

1.1.0부터 [Microsoft Store](https://apps.microsoft.com/detail/9P6PJJL1ZNDD)에서도 배포합니다. 스토어용 MSIX를 만들고 시험하는 방법은 [스토어 문서](store.md)에 있습니다.
