# WinGet 등록과 버전 제출

GravityDue는 아직 WinGet에 등록되지 않았습니다. 이 폴더의 [1.1.0 매니페스트](manifests/m/minstaar/GravityDue/1.1.0)로 최초 등록을 [신청했고](https://github.com/microsoft/winget-pkgs/pull/514596), 자동 검사를 통과해 관리자 검토를 기다리고 있습니다(2026년 12월 24일 기준). 이전 이름으로 낸 [신청 #493665](https://github.com/microsoft/winget-pkgs/pull/493665)는 병합되기 전에 닫았습니다. Windows 설치 파일은 [GitHub Releases](https://github.com/minstaar/gravitydue/releases/latest)에서 받을 수 있습니다.

## 최초 등록

1. GitHub에 v1.1.0을 게시합니다.
2. `minstaar.GravityDue.installer.yaml`의 `InstallerSha256`과 `ReleaseDate`를 게시한 설치 파일에 맞는지 확인합니다. 지금 값은 릴리스 초안에 올라간 설치 파일의 값이므로, 다시 빌드하지 않았다면 그대로 씁니다.

   ```powershell
   (Get-FileHash .\GravityDue_1.1.0_x64-setup.exe).Hash
   ```

3. 아래의 검사를 통과하면 포크의 `minstaar.GravityDue-1.1.0` 브랜치로 `microsoft/winget-pkgs`에 PR을 냅니다. 브랜치에는 `manifests/m/minstaar/GravityDue/1.1.0` 폴더만 들어 있습니다.

## 매니페스트 확인

PowerShell에서 저장소 루트로 이동한 뒤 WinGet의 매니페스트 검사를 실행합니다.

```powershell
winget validate --manifest winget\manifests\m\minstaar\GravityDue\1.1.0
```

최초 등록은 Microsoft의 [WinGet 패키지 저장소](https://github.com/microsoft/winget-pkgs)에 매니페스트를 제출하는 PR로 진행합니다. 설치·제거 자동 검증과 관리자 검토를 거쳐 병합됩니다.

매니페스트에는 버전에 맞는 릴리스 설치 파일 URL과 SHA-256 해시를 사용합니다. 설치 유형은 사용자별 설치를 지원하는 NSIS(`nullsoft`)입니다. `AppsAndFeaturesEntries`는 설치 파일이 Windows 앱 목록에 기록하는 이름과 게시자입니다.

## 후속 버전

[WinGet 워크플로](../.github/workflows/winget.yml)는 릴리스 게시 또는 수동 실행 시 [Komac](https://github.com/russellbanks/Komac)으로 새 버전 PR을 엽니다. 최초 등록이 병합되고 저장소 변수 `WINGET_ENABLED`를 `true`로 정해야 실행됩니다. 수동 실행은 변수와 관계없이 됩니다. 워크플로에는 WinGet 저장소 포크와 `WINGET_TOKEN` 시크릿이 필요합니다. 시크릿에는 `public_repo` 권한이 있는 classic PAT를 사용합니다. 최초 등록이 병합되면 `gh secret set WINGET_TOKEN`으로 토큰을 넣고 `gh variable set WINGET_ENABLED --body true`로 켭니다. 기존 릴리스를 다시 제출할 때는 워크플로를 수동으로 실행하며 릴리스 태그를 지정합니다.
