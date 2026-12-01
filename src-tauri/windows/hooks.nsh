; 설치 프로그램 훅. tauri.conf.json의 bundle.windows.nsis.installerHooks가 가리킵니다.

; '앱 및 기능'에 보이는 게시자를 minstaar로 고칩니다.
;
; Tauri는 게시자를 식별자 io.github.minstaar.gravitask의 둘째 마디에서 따와
; "github"로 적습니다. bundle.publisher를 바꾸면 고쳐지지만 그러면 안 됩니다 —
; 같은 값이 HKCU\Software\<게시자>\Gravitask, 즉 '이전 설치 위치'를 적어 두는
; 키 이름에도 쓰입니다. 바꾼 버전으로 업데이트하면 설치 프로그램이 옛 키를 못
; 찾아 빈 경로로 이전 버전을 지우려 듭니다. 이미 설치한 사람 전원이 밟는 길입니다.
;
; 그래서 키 이름은 그대로 두고, 설치가 끝난 뒤 보이는 값 하나만 덮어씁니다.
!macro NSIS_HOOK_POSTINSTALL
  WriteRegStr SHCTX "${UNINSTKEY}" "Publisher" "minstaar"
!macroend
