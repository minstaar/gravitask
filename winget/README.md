# WinGet 등록과 버전 제출

Gravitask의 패키지 ID는 `minstaar.Gravitask`입니다. 이 폴더의 [0.6.10 매니페스트](manifests/m/minstaar/Gravitask/0.6.10)는 [최초 등록 PR #493665](https://github.com/microsoft/winget-pkgs/pull/493665)에 제출한 버전입니다. 병합 상태는 PR에서 확인할 수 있습니다. Windows 설치 파일은 [GitHub Releases](https://github.com/minstaar/gravitask/releases/latest)에서 받을 수 있습니다.

## 매니페스트 확인

PowerShell에서 저장소 루트로 이동한 뒤 WinGet의 매니페스트 검사를 실행합니다.

```powershell
winget validate --manifest winget\manifests\m\minstaar\Gravitask\0.6.10
```

최초 등록은 Microsoft의 [WinGet 패키지 저장소](https://github.com/microsoft/winget-pkgs)에 매니페스트를 제출하는 PR로 진행합니다. 설치·제거 자동 검증과 관리자 검토를 거쳐 병합됩니다.

매니페스트에는 버전에 맞는 릴리스 설치 파일 URL과 SHA-256 해시를 사용합니다. 설치 유형은 사용자별 설치를 지원하는 NSIS(`nullsoft`)입니다. `AppsAndFeaturesEntries.Publisher`는 해당 버전이 Windows 앱 목록에 기록하는 값입니다. v0.6.10은 `github`이고, 이후 설치 파일은 [NSIS 설치 훅](../src-tauri/windows/hooks.nsh)으로 `minstaar`를 표시합니다.

## 후속 버전

[WinGet 워크플로](../.github/workflows/winget.yml)는 릴리스 게시 또는 수동 실행 시 [Komac](https://github.com/russellbanks/Komac)으로 새 버전 PR을 엽니다. 최초 등록이 병합되어야 기존 패키지의 새 버전을 제출할 수 있습니다. 워크플로에는 WinGet 저장소 포크와 `WINGET_TOKEN` 시크릿이 필요합니다. 시크릿에는 `public_repo` 권한이 있는 classic PAT를 사용합니다. 기존 릴리스를 다시 제출할 때는 워크플로를 수동으로 실행하며 릴리스 태그를 지정합니다.
