# winget 등록

`manifests/` 아래는 [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs)에
처음 올릴 매니페스트입니다. 경로가 winget-pkgs 안의 경로와 같으므로 그대로
복사해 넣으면 됩니다.

## 처음 한 번 (손으로)

1. GitHub에서 `microsoft/winget-pkgs`를 포크합니다.
2. 포크에 `manifests/m/minstaar/Gravitask/<버전>/`을 그대로 복사해 커밋합니다.
3. `microsoft/winget-pkgs`로 PR을 엽니다. PR 템플릿의 체크리스트를 채웁니다.
4. 검증 봇이 Windows 샌드박스에서 설치·제거를 시험합니다. 통과하면 사람
   검토를 거쳐 병합됩니다.

올리기 전에 로컬에서 검사합니다.

```powershell
winget validate --manifest winget\manifests\m\minstaar\Gravitask\0.6.10
```

설치 파일은 `nullsoft`(Tauri NSIS, 현재 사용자 설치)라 winget이 `/S`로 조용히
설치합니다. 설치 파일의 해시는 GitHub 릴리스 자산의 `digest`와 같습니다.

## 그다음부터 (자동)

병합된 뒤에는 릴리스를 게시할 때마다 `.github/workflows/winget.yml`이
[Komac](https://github.com/russellbanks/Komac)으로 새 버전 PR을 엽니다.
`WINGET_TOKEN` 시크릿(public_repo 권한의 classic PAT)이 있어야 합니다.

## 알아 둘 것

- 앱에 자체 업데이터가 있어서, winget으로 설치한 사람도 앱 안에서 먼저
  업데이트될 수 있습니다. winget은 설치된 버전을 레지스트리에서 다시 읽으므로
  어긋나지 않습니다.
- 설치 프로그램이 제거 항목의 게시자를 `github`로 적습니다(식별자
  `io.github.minstaar.gravitask`에서 따온 값). `AppsAndFeaturesEntries`가 이
  값에 맞춰져 있습니다.
