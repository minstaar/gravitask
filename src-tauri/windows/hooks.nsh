; 설치 프로그램 훅. tauri.conf.json의 bundle.windows.nsis.installerHooks가 가리킵니다.

; 1.0.x까지 이 앱의 이름은 Gravitask였습니다.
;
; Tauri는 제품 이름으로 설치 폴더, 제거 정보 키, 바로가기, 자동 실행 값을
; 정합니다. 이름만 바꾸면 새 설치 프로그램이 이전 설치를 알아보지 못해 앱이
; 두 벌 남고, 자동 실행은 지워지지 않은 옛 버전을 켭니다. 그래서 새 버전을 다
; 설치한 뒤 옛 설치의 바로가기와 자동 실행을 옮기고 프로그램 파일을 지웁니다.
;
; 할 일은 건드리지 않습니다. 새 버전이 처음 켜질 때 새 폴더로 복사합니다
; (src/migrate.rs).
!define OLD_NAME "Gravitask"
!define OLD_EXE "gravitask.exe"
!define OLD_BUNDLEID "io.github.minstaar.gravitask"
; 1.0.x는 게시자를 정하지 않아 Tauri가 식별자의 둘째 마디 "github"를 썼습니다.
!define OLD_MANUKEY "Software\github"
!define OLD_UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${OLD_NAME}"
!define RUN_KEY "Software\Microsoft\Windows\CurrentVersion\Run"
!define APPROVED_KEY "Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"

; 이전 Gravitask가 설치된 폴더. 없으면 빈 값
Var OldDir

; 설치 창이 뜰 때 자동 실행이 켜져 있었으면 그 값
Var KeptAutostart

; 설치 파일을 직접 열어 업데이트하면 "제거한 뒤 설치"가 기본으로 골라져 있습니다.
; 그때 도는 이전 버전의 제거 프로그램이 자동 실행 값을 지웁니다. 사용자는 업데이트를
; 했을 뿐인데 다음 로그인부터 위젯이 뜨지 않습니다. 그래서 제거하기 전에 값을 봐
; 두고, 설치가 끝난 뒤 없어졌으면 되돌립니다. 앱 안에서 하는 업데이트와 /S 설치는
; 제거 프로그램을 돌리지 않으므로 해당하지 않습니다.
!define MUI_CUSTOMFUNCTION_GUIINIT KeepAutostart
Function KeepAutostart
  ; 이 파일은 PRODUCTNAME이 정해지기 전에 읽혀서 이름을 직접 적습니다.
  ReadRegStr $KeptAutostart HKCU "${RUN_KEY}" "GravityDue"
FunctionEnd

!macro NSIS_HOOK_PREINSTALL
  ReadRegStr $OldDir SHCTX "${OLD_MANUKEY}\${OLD_NAME}" ""
  ${If} $OldDir != ""
    ${IfNot} ${FileExists} "$OldDir\${OLD_EXE}"
      ; 제거한 뒤에도 이 키는 남습니다.
      StrCpy $OldDir ""
    ${EndIf}
  ${EndIf}
  ${If} $OldDir != ""
    ; 두 버전이 같은 할 일 파일에 쓰지 않게 먼저 끕니다.
    !insertmacro CheckIfAppIsRunning "${OLD_EXE}" "${OLD_NAME}"
  ${EndIf}
!macroend

; 옛 바로가기가 있으면 새 바로가기로 바꿉니다. 사용자가 지운 것은 되살리지 않습니다.
!macro MoveShortcut dir
  !insertmacro IsShortcutTarget "${dir}\${OLD_NAME}.lnk" "$OldDir\${OLD_EXE}"
  Pop $0
  ${If} $0 = 1
    !insertmacro UnpinShortcut "${dir}\${OLD_NAME}.lnk"
    Delete "${dir}\${OLD_NAME}.lnk"
    ; 알리지 않으면 탐색기가 지운 아이콘을 수십 초 동안 바탕화면에 그대로 그려 둡니다.
    ; SHCNE_DELETE, SHCNF_PATHW | SHCNF_FLUSH
    System::Call 'shell32::SHChangeNotify(i 0x4, i 0x1005, w "${dir}\${OLD_NAME}.lnk", p 0)'
    CreateShortcut "${dir}\${PRODUCTNAME}.lnk" "$INSTDIR\${MAINBINARYNAME}.exe"
    !insertmacro SetLnkAppUserModelId "${dir}\${PRODUCTNAME}.lnk"
  ${EndIf}
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; 제거하면서 앱 데이터까지 지웠으면 새로 시작하겠다는 뜻이라 되돌리지 않습니다.
  ${If} $KeptAutostart != ""
  ${AndIf} ${FileExists} "$APPDATA\${BUNDLEID}\*.*"
    ReadRegStr $0 HKCU "${RUN_KEY}" "${PRODUCTNAME}"
    ${If} $0 == ""
      WriteRegStr HKCU "${RUN_KEY}" "${PRODUCTNAME}" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\""
    ${EndIf}
  ${EndIf}

  ${If} $OldDir != ""
    !insertmacro MoveShortcut "$SMPROGRAMS"
    !insertmacro MoveShortcut "$DESKTOP"

    ; 자동 실행. 꺼 둔 사람에게는 값이 없으므로 켜지지 않습니다.
    ReadRegStr $0 HKCU "${RUN_KEY}" "${OLD_NAME}"
    ${If} $0 != ""
      WriteRegStr HKCU "${RUN_KEY}" "${PRODUCTNAME}" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\""
      ; 작업 관리자에서 끈 상태는 다른 키의 이진 값에 있습니다. 함께 옮깁니다.
      System::Alloc 64
      Pop $1
      System::Call 'shlwapi::SHGetValueW(p 0x80000001, w "${APPROVED_KEY}", w "${OLD_NAME}", p 0, p r1, *i 64 r2) i .r3'
      ${If} $3 = 0
        System::Call 'shlwapi::SHSetValueW(p 0x80000001, w "${APPROVED_KEY}", w "${PRODUCTNAME}", i 3, p r1, i r2)'
      ${EndIf}
      System::Free $1
      DeleteRegValue HKCU "${RUN_KEY}" "${OLD_NAME}"
      DeleteRegValue HKCU "${APPROVED_KEY}" "${OLD_NAME}"
    ${EndIf}

    ; 방금 끈 프로그램의 파일은 잠깐 잠겨 있을 수 있습니다.
    ${For} $0 1 10
      Delete "$OldDir\${OLD_EXE}"
      ${IfNot} ${FileExists} "$OldDir\${OLD_EXE}"
        ${ExitFor}
      ${EndIf}
      Sleep 300
    ${Next}

    ; 못 지웠으면 제거 정보를 남깁니다. 다음 업데이트가 다시 지우고, 사용자가
    ; 직접 제거할 수도 있습니다.
    ${IfNot} ${FileExists} "$OldDir\${OLD_EXE}"
      ; 같은 폴더에 설치했으면 uninstall.exe는 이미 새 버전의 것입니다.
      ${If} $OldDir != $INSTDIR
        Delete "$OldDir\uninstall.exe"
        RMDir "$OldDir"
      ${EndIf}
      DeleteRegKey SHCTX "${OLD_UNINSTKEY}"
      DeleteRegKey SHCTX "${OLD_MANUKEY}\${OLD_NAME}"
      DeleteRegKey /ifempty SHCTX "${OLD_MANUKEY}"
    ${EndIf}
  ${EndIf}
!macroend

; 제거할 때 '앱 데이터 삭제'를 고르면 옮기고 남은 예전 폴더도 지웁니다. 남겨 두면
; 지웠다고 생각한 할 일이 그대로 있고, 다시 설치하면 되살아납니다. Gravitask를 따로
; 쓰고 있으면 두고 갑니다.
!macro NSIS_HOOK_POSTUNINSTALL
  ${If} $DeleteAppDataCheckboxState = 1
  ${AndIf} $UpdateMode <> 1
    ReadRegStr $0 SHCTX "${OLD_UNINSTKEY}" "DisplayName"
    ${If} $0 == ""
      SetShellVarContext current
      RmDir /r "$APPDATA\${OLD_BUNDLEID}"
      RmDir /r "$LOCALAPPDATA\${OLD_BUNDLEID}"
    ${EndIf}
  ${EndIf}
!macroend
