<script lang="ts">
  import { flushSync, tick, untrack } from 'svelte';
  import SettingsPanel from './lib/components/SettingsPanel.svelte';
  import Column, { WIDTH_MS } from './lib/components/Column.svelte';
  import QuickAdd from './lib/components/QuickAdd.svelte';
  import CardMenu from './lib/components/CardMenu.svelte';
  import {
    addCalendar,
    addCategory,
    addTask,
    saveFailure,
    calendars,
    endRepeat,
    firstWideLanes,
    skipOccurrence,
    completeTask,
    init,
    moveCategory,
    nudgeZoom,
    removeCalendar,
    removeCategory,
    removeTask,
    renameCategory,
    startCalendarPolling,
    syncCalendars,
    markSeeded,
    setPanelHeight,
    setPerPage,
    setZoom,
    startClock,
    store,
    undo,
    undoLast,
    updateTask,
    view,
    wasSeeded,
    ZOOM_STEPS,
  } from './lib/store.svelte';
  import { isMac, MOD_LABEL } from './lib/platform';
  import { MS_HOUR } from './lib/urgency';
  import { laneMetrics, lanesAt, lanesOnPage } from './lib/layout';
  import type { Backup } from './lib/backup';
  import { exportBackup, importBackup, readBackupFile } from './lib/transfer';
  import { DEFAULTS, loadSettings, saveSettings, type Settings } from './lib/settings';
  import { runNotifications } from './lib/notify';
  import { storageRecovery } from './lib/persist';
  import { explainUpdateError, installUpdate, onUpdateAvailable } from './lib/system';
  import { logError, reasonOf } from './lib/log';
  import { theme } from './lib/theme';
  import type { Repeat } from './lib/repeat';
  import type { NewTask, Task } from './lib/types';

  // 창 테두리를 없앴기 때문에 앱 안에서 끌 수 있는 영역을 직접 제공해야 합니다.
  const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
  const PAD = inTauri ? 12 : 32;

  /**
   * 새 할 일을 담을 주제.
   *
   * 이 줄이 도는 시점에는 저장된 주제 목록이 아직 없습니다 — 파일에서 읽어
   * 오니까요. 그래서 여기 잡히는 값은 씨앗 주제의 id이고, 그 주제를 지운
   * 사람에게는 아무 데도 없는 id입니다. 아래 effect가 목록이 도착하는 순간
   * 바로잡습니다.
   *
   * 씨앗 id를 글자로 적어 두지 않습니다. 적어 두면 그 문자열이 진실인 척
   * 하기 시작하고, 그게 이 버그의 뿌리였습니다.
   */
  let categoryId = $state(store.categories[0].id);

  // 없어진 주제를 가리키고 있으면 첫 주제로 데려옵니다. 목록이 도착하는
  // 순간과 주제를 지우는 순간, 두 번 다 여기서 걸립니다.
  $effect(() => {
    const list = store.categories;
    if (list.length > 0 && !list.some((c) => c.id === categoryId)) categoryId = list[0].id;
  });
  let quickAdd: QuickAdd | undefined = $state();
  let reducedMotion = $state(false);
  let panel: HTMLElement | undefined = $state();

  /** 마우스가 올라와 있거나 포커스를 쥐고 있으면 조작 중으로 봅니다 */
  let hovering = $state(false);
  let focused = $state(false);
  const interacting = $derived(hovering || focused);

  /** 편집 모드. 평소에는 위젯을 깔끔하게 두고, 손댈 때만 조작부를 드러냅니다 */
  let editing = $state(false);

  /**
   * 방금 완료한 항목을 잠깐 띄웁니다.
   *
   * 이 팝업이 되돌릴 수 있는 범위를 정하는 건 아닙니다. 실제 범위는 store의
   * 되돌리기 스택이 쥐고 있고(최근 10개), 팝업은 방금 누른 것을 알아채게 하는
   * 역할만 합니다. 그래서 팝업이 사라져도 Ctrl+Z는 계속 듣습니다 — 버튼에
   * 단축키를 같이 적어 그 사실을 알립니다.
   */
  let toast = $state<{ title: string; kind: ToastKind; why?: string } | null>(null);
  /** 켤 때 깨진 저장 파일을 찾았으면. 닫을 때까지 남깁니다 */
  let recovery = $state<'restored' | 'lost' | null>(null);

  $effect(() => {
    void storageRecovery().then((how) => (recovery = how));
  });

  let toastTimer: ReturnType<typeof setTimeout> | undefined;

  const UNDO_WINDOW = 7000;

  /**
   * 카드가 빠지는 동안 남은 카드들을 붙잡아 둡니다.
   *
   * 빠지는 애니메이션과 내려앉음이 겹치면 무엇이 사라졌는지 눈이 놓칩니다.
   * 빠지는 쪽이 끝난 뒤에 나머지가 움직이면 순서가 읽힙니다.
   */
  let settleDelay = $state(0);
  let settleTimer: ReturnType<typeof setTimeout> | undefined;

  function holdSettle() {
    if (reducedMotion) return;
    settleDelay = theme.motion.completeMs;
    clearTimeout(settleTimer);
    settleTimer = setTimeout(() => (settleDelay = 0), theme.motion.completeMs);
  }

  type ToastKind = 'complete' | 'delete' | 'skip' | 'fail' | 'update';
  const TOAST_LABEL = {
    complete: '완료',
    delete: '삭제됨',
    skip: '건너뜀',
    fail: '저장 실패',
    update: '업데이트 실패',
  } as const;

  function flash(title: string, kind: ToastKind, why?: string) {
    toast = { title, kind, why };
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (toast = null), UNDO_WINDOW);
  }

  /**
   * 쓰기 하나를 지켜봅니다.
   *
   * 저장은 전부 눌러 놓고 기다리지 않는 구조입니다 — 그래야 클릭이 즉시
   * 반응합니다. 문제는 실패했을 때였습니다. `void addTask(...)`가 거절되면
   * 아무도 받지 않아 조용히 사라지고, 입력칸은 이미 비워졌고, 카드는 안
   * 생깁니다. 사용자 눈에는 "추가를 눌렀는데 아무 일도 안 일어남"입니다.
   *
   * persist.ts가 두 번 시도하고도 안 되면 그대로 던지기로 한 것은, 저장이
   * 안 됐다는 사실이 묻히면 안 되기 때문입니다. 그 뜻이 화면까지 오려면
   * 여기서 받아야 합니다.
   */
  /**
   * 기다리지 않는 저장(주제·배율)의 실패를 화면으로 올립니다.
   *
   * 그쪽은 화면이 먼저 바뀌고 저장이 뒤따르는 구조라, 실패해도 눈에는
   * 성공한 것처럼 보입니다. 껐다 켜야 되돌아간 것을 알게 되는데, 그때는
   * 무엇 때문이었는지 짚을 수가 없습니다.
   */
  $effect(() => {
    const failed = saveFailure.last;
    if (failed) untrack(() => flash(failed.what, 'fail', failed.reason));
  });

  function watch(work: Promise<unknown>, title: string): void {
    void work.catch((err) => {
      // 로그 파일에도 남깁니다. 화면의 팝업은 7초 뒤 사라지지만, 사용자
      // PC에서 무슨 일이 있었는지 나중에 물어볼 수 있는 곳은 파일뿐입니다.
      logError('저장 실패', err);
      flash(title, 'fail', reasonOf(err));
    });
  }

  function onComplete(task: Task) {
    holdSettle();
    watch(completeTask(task), task.title);
    flash(task.title, 'complete');
  }

  async function undoComplete() {
    if (!(await undoLast())) return;
    clearTimeout(toastTimer);
    toast = null;
  }

  /* ---------- 카드 우클릭: 수정과 삭제 ---------- */

  let menu = $state<{ task: Task; x: number; y: number } | null>(null);

  /**
   * 고치는 중인 항목.
   *
   * 이름이 editTarget인 것은 이 파일에 이미 editing이 있기 때문입니다 —
   * 그쪽은 설정 화면이 열렸는지를 가리킵니다.
   */
  let editTarget = $state<Task | null>(null);

  function startEdit(task: Task) {
    menu = null;
    editTarget = task;
  }

  function onDelete(task: Task) {
    menu = null;
    // 지우는 항목을 고치던 중이었다면 그 상태도 함께 놓아 줍니다.
    if (editTarget?.id === task.id) editTarget = null;
    holdSettle();
    watch(removeTask(task), task.title);
    flash(task.title, 'delete');
  }

  function commitEdit(
    id: string,
    patch: { title: string; due: number; categoryId: string; repeat?: Repeat }
  ) {
    watch(updateTask(id, patch), patch.title);
    editTarget = null;
  }

  /**
   * 반복만 뗍니다. 카드는 그대로 남습니다.
   *
   * 되돌리기 팝업을 띄우지 않습니다. 완료·삭제와 달리 눈앞에서 사라지는 것이
   * 없어서 팝업이 알려 줄 것이 없고, 되돌리려면 그 카드를 다시 우클릭해
   * 수정에서 반복을 걸면 됩니다 — 방금 한 일이 화면에 그대로 있으니까요.
   */
  function onEndRepeat(task: Task) {
    menu = null;
    watch(endRepeat(task), task.title);
  }

  /**
   * 이번 회차만 건너뜁니다.
   *
   * 완료와 같은 팝업을 띄웁니다. 카드가 눈앞에서 다음 날짜로 굴러가 버리므로,
   * 잘못 눌렀을 때 되돌릴 자리가 보여야 하는 것은 완료와 똑같습니다.
   */
  function onSkip(task: Task) {
    menu = null;
    holdSettle();
    watch(skipOccurrence(task), task.title);
    flash(task.title, 'skip');
  }

  /**
   * 열린 팝오버만큼 패널 아래에 자리를 잡아 둡니다.
   *
   * 달력과 시각 목록은 position:absolute라 패널 높이에 잡히지 않습니다. 창이
   * 패널 크기를 따라가고 넘치는 부분은 잘리므로, 할 일이 적어 기둥이 짧을 때는
   * 달력 아래쪽 두 줄이 창 밖으로 나가 눌리지 않았습니다.
   *
   * 자리를 QuickAdd 안이 아니라 패널 맨 아래에 잡습니다. 폼 안에 잡으면 달력을
   * 열 때마다 기둥이 통째로 밀려 내려가는데, 읽던 것이 움직이는 쪽이 잘리는
   * 것만큼 나쁩니다. 아래에 잡으면 창만 아래로 자라고 달력이 기둥을 덮습니다.
   *
   * 기준을 spacer의 위쪽 모서리로 잡는 것이 핵심입니다. 패널 바닥을 기준으로
   * 재면 자리를 넓힐수록 바닥이 내려가 다시 재게 되고 되먹임이 멈추지 않습니다.
   * spacer의 위쪽은 제 높이와 무관하므로 고정점이 됩니다.
   */
  /**
   * 기둥이 쓸 수 있는 높이.
   *
   * 화면 높이의 일부만 씁니다. 구역마다 '최대 몇 개'를 손으로 정하는 대신
   * 예산 하나를 주면, 몇 개가 들어가는지는 화면이 답합니다 — 노트북과 외부
   * 모니터에서 답이 다르니 사람이 미리 맞힐 수 있는 값이 아닙니다.
   *
   * 예산에서 밀려난 카드는 접히지 않고 구역 안에서 끌어 볼 수 있습니다.
   */
  let screenHeight = $state(1080);
  let screenWidth = $state(1920);

  $effect(() => {
    const read = () => {
      screenHeight = window.screen?.availHeight || window.innerHeight;
      screenWidth = window.screen?.availWidth || window.innerWidth;
    };
    read();
    window.addEventListener('resize', read);
    return () => window.removeEventListener('resize', read);
  });

  /**
   * 기둥 위아래로 늘 붙어 있는 것들(제목줄·입력줄·주제 편집·여백)의 높이.
   *
   * 재서 구합니다. 나열해서 더하면 편집 패널을 열고 닫을 때마다 빠뜨립니다.
   * 기둥이 줄면 패널도 같이 줄어 이 값은 그대로라, 되먹임이 생기지 않습니다.
   *
   * 다만 '늘 붙어 있는 것'만 셉니다. 높이가 오르내리는 것을 여기 넣으면 그
   * 오르내림이 그대로 기둥의 예산이 되어, 손만 올려도 눈금이 다시 짜입니다.
   */
  let chromeHeight = $state(150);

  /**
   * 마감·반복 줄이 실제로 차지하는 세로 자리. 없으면 0.
   *
   * margin까지 셉니다. 입력줄과의 간격을 gap이 아니라 이 상자의 margin으로
   * 냈기 때문에(그래야 slide가 같이 줄입니다), margin을 빼먹으면 상자가
   * 빠지는 순간 7px이 설명되지 않은 채 튑니다.
   */
  function revealSpace(root: HTMLElement): number {
    const el = root.querySelector('.reveal');
    if (!el) return 0;
    const cs = getComputedStyle(el);
    return el.getBoundingClientRect().height + (parseFloat(cs.marginTop) || 0);
  }

  $effect(() => {
    if (!panel) return;
    const root = panel;
    const measure = () => {
      const col = root.querySelector('.column');
      if (!col) return;
      /**
       * 설정 카드는 빼고 잽니다.
       *
       * 넣어서 재면 설정을 열 때마다 기둥의 예산이 그만큼 깎여 위젯이 줄어듭니다.
       * 설정을 아래에 펼치기로 한 이유가 '무엇을 바꾸든 결과가 위에 그대로
       * 보이는 것'인데, 그 위젯이 쪼그라들면 앞뒤가 맞지 않습니다. 설정 영역은
       * 제 상한을 따로 가지고 있으므로 창은 예측 가능한 만큼만 커집니다.
       */
      const editor = root.querySelector('.editor');
      /**
       * 마감·반복 줄도 뺍니다.
       *
       * 이 줄들은 손을 올리면 나타나고 떼면 사라집니다. 그대로 세면 chrome이
       * 67px씩 오르내리고, 그만큼 기둥의 예산이 깎였다 늘었다 합니다. 예산이
       * 바뀌면 구역 높이가 다시 나뉘므로, 마우스를 스치기만 해도 카드가
       * 재배치되고 지남 구역의 카드가 밀려납니다.
       *
       * 빼고 재면 예산은 접히든 펴지든 같은 값입니다. 펼친 동안에는 위젯이
       * 의도한 상한보다 67px 커지지만, 그건 손을 대고 있는 잠깐이고
       * 눈금이 흔들리는 것과는 견줄 일이 아닙니다.
       */
      const gap =
        root.getBoundingClientRect().height -
        col.getBoundingClientRect().height -
        (editor?.getBoundingClientRect().height ?? 0) -
        revealSpace(root);
      const next = Math.round(gap / (view.zoom || 1));
      if (Number.isFinite(next) && Math.abs(next - chromeHeight) > 1) chromeHeight = next;
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(root);
    return () => observer.disconnect();
  });

  /**
   * 위젯이 화면에서 차지할 높이. 손으로 정했으면 그 값, 아니면 화면 비율.
   *
   * 화면 픽셀입니다. 아래에서 배율로 나눠 CSS 픽셀 예산으로 바꿉니다 — 그래서
   * 배율을 바꿔도 위젯이 차지하는 자리는 그대로이고, 그 안에 카드가 더/덜
   * 들어갑니다. 배율은 '얼마나 크게', 이 값은 '얼마나 큰 자리'입니다.
   */
  const panelScreenHeight = $derived(
    view.panelHeight ?? screenHeight * theme.layout.maxHeightFraction
  );

  const columnBudget = $derived(
    Math.round(panelScreenHeight / (view.zoom || 1)) - chromeHeight
  );

  /**
   * 새 버전이 있으면 위젯이 직접 한 줄로 알립니다.
   *
   * 예전에는 트레이 메뉴 글자가 바뀌는 것이 유일한 통로였습니다. 열어 봐야
   * 보이고, 열어 볼 이유를 모르는 사람에게는 없는 것과 같았습니다. 시작할 때와
   * 6시간마다 같은 확인이 도니, 이 한 줄이 '켜져 있을 때'와 '껐다 켰을 때'를
   * 함께 덮습니다.
   *
   * 이 세션에서 닫으면 다시 띄우지 않습니다. 업데이트는 급한 일이 아니고,
   * 급하지 않은 것이 계속 말을 걸면 그때부터 잡음입니다.
   */
  let available = $state<string | null>(null);
  let installing = $state(false);

  $effect(() => {
    let stop: (() => void) | undefined;
    void onUpdateAvailable((v) => (available = v)).then((fn) => (stop = fn));
    return () => stop?.();
  });

  /** 알림·시스템 설정. 파일에서 읽어 오고, 바꾸면 바로 저장합니다 */
  let settings = $state<Settings>({ ...DEFAULTS });

  $effect(() => {
    void loadSettings().then((saved) => (settings = saved));
  });

  async function takeBackup(backup: Backup) {
    const result = await importBackup(backup);
    settings = result.settings;
    return result.added;
  }

  function patchSettings(patch: Partial<Settings>) {
    settings = { ...settings, ...patch };
    watch(saveSettings(settings), '설정');
  }

  /**
   * 시계가 움직일 때마다 알림을 살핍니다.
   *
   * 시각을 미리 예약하지 않습니다. 예약해 두면 절전에서 깨어났을 때, 마감을
   * 고쳤을 때, 할 일을 지웠을 때마다 예약을 손봐야 하고 그중 하나만 빠뜨려도
   * 엉뚱한 알림이 갑니다. 매 틱에 지금 상태를 보고 판단하면 그런 어긋남이
   * 생길 자리가 없습니다.
   */
  $effect(() => {
    const at = store.now;
    void runNotifications(store.tasks, store.categories, settings, at);
  });

  /**
   * 설정 영역이 쓸 수 있는 높이.
   *
   * 주제가 몇 개든 이 상한을 넘지 않으므로, 설정을 열었을 때 창이 얼마나
   * 커질지 예측 가능합니다. 넘치는 만큼은 영역 안에서 끌어 봅니다.
   */
  /**
   * 아래 가장자리를 끌어 높이를 정합니다.
   *
   * 창 크기를 OS에 맡기지 않습니다. 손잡이는 예산 하나만 바꾸고 창은 지금처럼
   * fitWindow가 내용에 맞춰 정합니다 — 그래야 OS와 우리가 창 크기를 두고
   * 다투지 않습니다. 그 다툼이 `ZOOM_STEPS` 주석이 경고하던 바로 그 문제입니다.
   *
   * clientY는 뷰포트 좌표라 배율의 영향을 받지 않습니다. 저장하는 값도 화면
   * 픽셀이므로 여기서는 배율로 나누지 않습니다.
   */
  let dragging = $state(false);

  /**
   * 지금 눈에 보이는 높이. 높이 조절은 저장된 값이 아니라 여기서 출발합니다.
   *
   * 저장된 값은 상한일 뿐이라 화면과 양쪽으로 어긋납니다. 할 일이 적으면
   * 위젯이 상한보다 한참 짧고, 끝까지 줄이면 위젯은 최소 높이에서 멈췄는데
   * 상한만 더 내려갑니다. 어느 쪽이든 상한에서 출발하면 그 차이만큼은 끌어도
   * 화면이 그대로라 손잡이가 고장 난 것처럼 느껴집니다.
   *
   * 기둥은 미끄러지며 바뀌므로 중간 높이를 재지 않고 정해진 높이를 읽습니다.
   */
  function shownHeight(): number {
    const col = panel?.querySelector<HTMLElement>('.column');
    if (!col) return panelScreenHeight;
    return Math.round((parseFloat(col.style.height) + chromeHeight) * (view.zoom || 1));
  }

  function grabHeight(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    const handle = e.currentTarget as HTMLElement;
    const startY = e.clientY;
    const startH = shownHeight();
    dragging = true;
    // 포인터 캡처는 있으면 좋고 없어도 됩니다. 여기서 던지면 끌기가 통째로
    // 죽으므로 삼킵니다.
    try {
      handle.setPointerCapture(e.pointerId);
    } catch {
      /* 캡처 없이도 끌립니다 */
    }

    const move = (ev: PointerEvent) => setPanelHeight(startH + (ev.clientY - startY));
    const done = () => {
      dragging = false;
      try {
        handle.releasePointerCapture(e.pointerId);
      } catch {
        /* 잡은 적이 없으면 놓을 것도 없습니다 */
      }
      handle.removeEventListener('pointermove', move);
      handle.removeEventListener('pointerup', done);
      handle.removeEventListener('pointercancel', done);
      handle.removeEventListener('lostpointercapture', done);
    };
    handle.addEventListener('pointermove', move);
    handle.addEventListener('pointerup', done);
    handle.addEventListener('pointercancel', done);
    handle.addEventListener('lostpointercapture', done);
  }

  /**
   * 양옆 가장자리를 끌어 한 화면에 보이는 주제 수를 정합니다.
   *
   * 폭을 픽셀로 받지 않고 주제 수로 끊습니다. 레인 하나가 주제 하나라, 그
   * 사이의 폭은 레인을 쪼그라뜨려 제목만 자를 뿐 아무것도 더 보여 주지
   * 않습니다. 끄는 동안 가장 가까운 주제 수로 붙고, 저장 값은 예전 설정과
   * 같은 perPage라 옮길 데이터가 없습니다.
   *
   * 끄는 쪽의 반대편 가장자리가 제자리에 남습니다. 어느 쪽을 끌어도 새 주제는
   * 오른쪽 끝에 붙습니다 — 끄는 방향에 따라 주제 순서가 달라지면 안 되고, 시간
   * 눈금이 왼쪽에 있어 눈금과 레인이 함께 움직이는 편이 읽기 쉽습니다.
   */
  let widening = $state<'left' | 'right' | null>(null);

  const screenLeft = () =>
    (window.screen as Screen & { availLeft?: number }).availLeft ?? 0;
  /** 오른쪽으로 늘릴 때와 왼쪽으로 늘릴 때 창이 쓸 수 있는 폭 */
  const roomRight = () => screenLeft() + (window.screen?.availWidth ?? 0) - window.screenX;
  const roomLeft = () => window.screenX + window.outerWidth - screenLeft();

  /** 주제 n개를 펼친 창의 폭 */
  function windowWidth(n: number): number {
    // 기둥을 감싼 카드의 안쪽 여백. 빼먹으면 그만큼 화면 밖으로 나갑니다.
    // 패널과 기둥의 폭을 재서 빼지 않습니다. 폭이 미끄러지는 동안에는 둘이 따로
    // 변해서, 켠 직후에 재면 레인 하나만큼 크게 나옵니다.
    const card = panel?.querySelector('.widget');
    const css = card ? getComputedStyle(card) : null;
    const frame = css
      ? [css.paddingLeft, css.paddingRight, css.borderLeftWidth, css.borderRightWidth]
          .map((v) => parseFloat(v) || 0)
          .reduce((a, b) => a + b, 0)
      : 0;
    return Math.ceil((laneMetrics(n).width + frame) * (view.zoom || 1)) + PAD * 2;
  }

  /**
   * 이 화면에 들어가는 주제 수.
   *
   * 배율을 키우거나 작은 모니터로 옮기면 펼쳐 둔 주제가 화면보다 넓어질 수
   * 있습니다. 넘치는 주제는 페이지로 넘깁니다. 저장된 값은 건드리지 않으므로
   * 배율을 되돌리면 다시 펼쳐집니다.
   */
  let screenLanes = $state(theme.layout.maxTopicsPerPage);
  /** 펼친 주제가 다 들어간 창의 폭. 미끄러지는 중간 폭이 아니라 끝난 뒤의 폭입니다 */
  let spread = 0;

  $effect(() => {
    let most = theme.layout.maxTopicsPerPage;
    while (most > 1 && windowWidth(most) > screenWidth) most--;
    screenLanes = most;

    // 한 화면의 주제 수가 아니라 지금 쪽에 놓인 주제 수입니다. 마지막 쪽은 더 좁습니다.
    const width = windowWidth(Math.min(pageLanes, most));
    untrack(() => {
      const grew = width - spread;
      spread = width;
      // 끄는 동안에는 손잡이가 화면 끝에서 멈춥니다. 여기는 배율이나 주제가 늘 때와,
      // 왼쪽으로 펼칠 수 없어 그냥 넘긴 쪽이 더 넓을 때입니다.
      if (revealed && !widening && !leftOpen) void pullOnScreen(grew);
    });
  });

  function lanesForWidth(target: number, room: number): number {
    const z = view.zoom || 1;
    let most = Math.min(theme.layout.maxTopicsPerPage, Math.max(1, sorted.length));
    // 화면 밖으로 늘리지 않게. 이미 걸쳐 있다고 줄이지는 않습니다.
    // 창 위치를 모르면(브라우저 등) 막지 않습니다.
    if (room > 0) {
      while (most > shownLanes && windowWidth(most) > room) most--;
    }
    return lanesAt(target / z, most);
  }

  function grabWidth(e: PointerEvent) {
    // 왼쪽을 막 놓아 창을 되돌리는 중이면 그 0.3초는 받지 않습니다
    if (e.button !== 0 || leftOpen) return;
    e.preventDefault();
    const handle = e.currentTarget as HTMLElement;
    const startX = e.clientX;
    const startW = laneMetrics(shownLanes).width * (view.zoom || 1);
    widening = 'right';
    try {
      handle.setPointerCapture(e.pointerId);
    } catch {
      /* 캡처 없이도 끌립니다 */
    }

    const move = (ev: PointerEvent) => {
      const n = lanesForWidth(startW + (ev.clientX - startX), roomRight());
      if (n !== shownLanes) setPerPage(n);
    };
    const done = () => {
      widening = null;
      try {
        handle.releasePointerCapture(e.pointerId);
      } catch {
        /* 잡은 적이 없으면 놓을 것도 없습니다 */
      }
      handle.removeEventListener('pointermove', move);
      handle.removeEventListener('pointerup', done);
      handle.removeEventListener('pointercancel', done);
      handle.removeEventListener('lostpointercapture', done);
    };
    handle.addEventListener('pointermove', move);
    handle.addEventListener('pointerup', done);
    handle.addEventListener('pointercancel', done);
    handle.addEventListener('lostpointercapture', done);
  }

  /**
   * 왼쪽을 끄는 동안 창을 왼쪽으로 넓혀 두고 패널을 그 오른쪽 끝에 붙입니다.
   *
   * 그러면 폭이 바뀌어도 창은 그대로라, 오른쪽을 끌 때와 똑같은 전환이 좌우만
   * 뒤집혀 돕니다.
   *
   * 넓히고 되돌리는 순간이 문제입니다. 창은 즉시 움직이는데 웹뷰의 그림은 한
   * 프레임 늦어서, 그냥 옮기면 위젯이 통째로 튑니다. 그래서 창의 양쪽 끝에
   * 위젯을 한 벌씩 미리 그려 두고 창만 옮깁니다 — 한 벌이 있던 자리에 다른 한
   * 벌이 정확히 옵니다. 창을 화면보다 넓게 잡아 나머지 한 벌은 늘 화면 밖입니다.
   */
  let leftOpen = $state(false);
  /** 넓혀 둔 창의 폭. 0이면 창은 패널을 따라갑니다 */
  let openWidth = 0;
  let closeTimer: ReturnType<typeof setTimeout> | undefined;
  /** 넓히기와 되돌리기가 겹치지 않게 한 줄로 세웁니다 */
  let edgeWork: Promise<void> = Promise.resolve();

  /**
   * 왼쪽 손잡이를 띄울 수 있는가.
   *
   * 배율이 다른 모니터가 섞여 있으면 뺍니다. 넓힌 창이 옆 모니터에 더 많이
   * 걸치면 Windows가 창의 배율을 그쪽으로 바꿔 위젯 크기가 달라집니다.
   */
  let canDragLeft = $state(false);
  /** 모든 모니터를 합친 폭. 물리 픽셀 */
  let desktopWidth = 0;

  // 모니터는 꽂고 뺄 수 있으니 손이 올라올 때마다 다시 봅니다
  $effect(() => {
    if (!inTauri || isMac || !hovering) return;
    void import('@tauri-apps/api/window')
      .then(({ availableMonitors }) => availableMonitors())
      .then((all) => {
        const lefts = all.map((m) => m.position.x);
        const rights = all.map((m) => m.position.x + m.size.width);
        desktopWidth = Math.max(...rights) - Math.min(...lefts);
        canDragLeft = all.length > 0 && all.every((m) => m.scaleFactor === all[0].scaleFactor);
      })
      .catch((err) => console.error('모니터를 읽지 못했습니다', err));
  });

  const physical = (css: number) => Math.round(css * (window.devicePixelRatio || 1));

  async function shiftWindow(dx: number, width: number, height: number, widened: boolean) {
    const { invoke } = await import('@tauri-apps/api/core');
    await invoke('shift_window', {
      dx,
      width: physical(width),
      height: physical(height),
      widened,
    });
  }

  /** 패널을 반대쪽 끝으로 보내고, 있던 자리에는 똑같은 그림을 남깁니다 */
  function leaveGhost(toRight: boolean): HTMLElement | undefined {
    if (!panel) return;
    const z = view.zoom || 1;
    const at = panel.getBoundingClientRect();
    const ghost = panel.cloneNode(true) as HTMLElement;
    ghost.inert = true;
    ghost.style.position = 'absolute';
    ghost.style.left = `${at.left / z}px`;
    ghost.style.top = `${at.top / z}px`;
    // 적던 글자는 속성이 아니라서 복제되지 않습니다
    const typed = panel.querySelectorAll('input');
    ghost.querySelectorAll('input').forEach((el, i) => (el.value = typed[i].value));
    flushSync(() => (leftOpen = toRight));
    panel.after(ghost);
    return ghost;
  }

  /**
   * 새로 놓은 그림이 화면에 나올 때까지 기다립니다.
   *
   * 배치가 끝난 것(settled)과 화면에 나온 것은 다릅니다. 막 넓힌 창은 그림을
   * 새로 잡느라 몇 프레임이 더 걸리고, 그 전에 창을 옮기면 위젯이 한 프레임
   * 사라집니다. 60ms는 손잡이가 한 칸을 넘기 전에 지나갑니다.
   */
  async function shownOnScreen() {
    await settled();
    await new Promise((resolve) => setTimeout(resolve, 60));
    await settled();
  }

  function openLeft(): Promise<void> {
    clearTimeout(closeTimer);
    return (edgeWork = edgeWork.then(async () => {
      if (leftOpen || !panel) return;
      // 오른쪽을 막 놓았다면 창이 아직 패널보다 넓을 수 있습니다. 먼저 맞춥니다.
      widthUntil = 0;
      while (fitting) await settled();
      await requestFit();

      const shown = lastW;
      let ghost: HTMLElement | undefined;
      try {
        openWidth = shown + Math.ceil(desktopWidth / (window.devicePixelRatio || 1));
        await requestFit();
        ghost = leaveGhost(true);
        await shownOnScreen();
        await shiftWindow(physical(shown) - physical(openWidth), openWidth, lastH, true);
      } catch (err) {
        // 넓히지 못했으면 원래대로 둡니다. 폭은 바뀌되 오른쪽으로 자랍니다.
        console.error('왼쪽 가장자리 준비 실패', err);
        leftOpen = false;
        openWidth = 0;
      } finally {
        ghost?.remove();
      }
    }));
  }

  function closeLeft(): void {
    clearTimeout(closeTimer);
    closeTimer = setTimeout(() => {
      edgeWork = edgeWork.then(async () => {
        if (!leftOpen || widening) return;
        const ghost = leaveGhost(false);
        await shownOnScreen();
        const { width, height } = panelSize();
        try {
          await shiftWindow(physical(openWidth) - physical(width), width, height, false);
          [lastW, lastH] = [width, height];
        } catch (err) {
          lastW = lastH = 0;
          console.error('왼쪽 가장자리 마무리 실패', err);
        }
        openWidth = 0;
        ghost?.remove();
        void requestFit();
      });
    }, WIDTH_MS + 120);
  }

  /**
   * 왼쪽 가장자리를 끕니다.
   *
   * 마우스 자리를 이벤트에서 읽지 않고 OS에 묻습니다. 창이 움직이는 동안
   * 이벤트의 좌표는 옮기기 전 창을 기준으로 계산되어 한 칸 폭만큼 틀릴 때가
   * 있고, 그러면 주제 수가 한 번 되돌아갔다 옵니다. 이벤트는 '움직였다'는
   * 신호로만 씁니다.
   */
  function grabLeft(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    const handle = e.currentTarget as HTMLElement;
    const startW = laneMetrics(shownLanes).width * (view.zoom || 1);
    const room = roomLeft();
    const cursorX = async () => {
      const { cursorPosition } = await import('@tauri-apps/api/window');
      return (await cursorPosition()).x / (window.devicePixelRatio || 1);
    };
    const start = cursorX();
    /** 손을 뗀 자리 */
    let released: Promise<number> | null = null;
    let running = false;
    let again = false;
    widening = 'left';
    try {
      handle.setPointerCapture(e.pointerId);
    } catch {
      /* 캡처 없이도 끌립니다 */
    }

    const follow = async () => {
      again = true;
      if (running) return;
      running = true;
      try {
        while (again) {
          again = false;
          const moved = (await start) - (await (released ?? cursorX()));
          // 누르기만 한 것으로는 창을 건드리지 않습니다
          if (Math.abs(moved) < 4 && !leftOpen) continue;
          await openLeft();
          const n = lanesForWidth(startW + moved, room);
          if (n !== shownLanes) setPerPage(n);
        }
      } catch (err) {
        console.error('왼쪽 가장자리를 끌지 못했습니다', err);
      } finally {
        running = false;
        if (released) closeLeft();
      }
    };
    const move = () => void follow();
    const done = () => {
      widening = null;
      released = cursorX();
      void follow();
      try {
        handle.releasePointerCapture(e.pointerId);
      } catch {
        /* 잡은 적이 없으면 놓을 것도 없습니다 */
      }
      handle.removeEventListener('pointermove', move);
      handle.removeEventListener('pointerup', done);
      handle.removeEventListener('pointercancel', done);
      handle.removeEventListener('lostpointercapture', done);
    };
    handle.addEventListener('pointermove', move);
    handle.addEventListener('pointerup', done);
    handle.addEventListener('pointercancel', done);
    handle.addEventListener('lostpointercapture', done);
  }

  /**
   * 왼쪽 손잡이를 두 번 누르면 기본 주제 수로. 결과는 오른쪽 손잡이와 같습니다.
   *
   * 끌 때와 달리 자리가 모자라도 멈추지 않습니다. 두 번 눌렀는데 아무 일도
   * 없으면 고장으로 보입니다. 왼쪽에 자리가 없으면 오른쪽으로 펼칩니다.
   */
  async function resetLeft() {
    const n = Math.min(theme.layout.topicsPerPage, screenLanes, sorted.length || 1);
    if (n === shownLanes) return;
    if (n > shownLanes && windowWidth(n) > roomLeft()) {
      // 첫 번째 누름에서 손이 흔들렸으면 창이 왼쪽으로 열려 있습니다. 닫힌 뒤에 펼칩니다.
      await leftClosed();
      setPerPage(n);
      return;
    }
    try {
      await openLeft();
      setPerPage(n);
    } finally {
      closeLeft();
    }
  }

  /** 넓은 쪽을 펼치느라 옮긴 창. 옮긴 뒤의 자리와 아직 되돌리지 않은 거리(물리 픽셀)입니다 */
  let lent: { x: number; y: number; dx: number; dy: number } | null = null;
  let turning: Promise<void> = Promise.resolve();

  /**
   * 쪽을 넘깁니다.
   *
   * 마지막 쪽은 주제가 모자라 좁습니다. 좁은 채로 화면 오른쪽 끝에 붙여 두고 넓은
   * 쪽으로 돌아오면 넓어진 만큼 화면 밖으로 나갑니다. 오른쪽에 자리가 없으면
   * 왼쪽으로 펼치고, 그렇게 펼친 것은 좁은 쪽으로 갈 때 왼쪽에서 접어 놓아둔
   * 자리로 되돌립니다. 그러지 않으면 쪽을 오갈 때마다 위젯이 왼쪽으로 밀립니다.
   * 쪽마다 카드 수가 달라 아래로 넘칠 때도 같습니다.
   *
   * 그 사이 사용자가 옮겼다면 옮긴 자리가 사용자의 자리이므로 되돌리지 않습니다.
   */
  function turnPage(next: number): Promise<void> {
    if (!inTauri) {
      pageWanted = next;
      return Promise.resolve();
    }
    return (turning = turning
      .then(async () => {
        if (next === pageWanted) return;
        // 가장자리를 막 놓았으면 창이 아직 넓혀져 있습니다. 닫힌 뒤에 잽니다.
        await leftClosed();

        const from = await windowAt();
        const back = lent && lent.x === from.x && lent.y === from.y ? lent : { dx: 0, dy: 0 };
        lent = null;
        const width = windowWidth(lanesOnPage(sorted.length, shownLanes, next));
        const grew = width - windowWidth(pageLanes);
        // 폭은 올림해서 잡으므로 1px쯤 어긋날 수 있습니다
        const fromLeft =
          canDragLeft &&
          (grew > 0
            ? width > roomRight() && width <= roomLeft()
            : grew < 0 && physical(-grew) <= back.dx + 2);

        if (fromLeft) {
          try {
            await openLeft();
            await showPage(next, back.dy);
          } finally {
            closeLeft();
          }
          await leftClosed();
        } else {
          await showPage(next, back.dy);
          // 다 좁아진 뒤에 되돌립니다. 먼저 옮기면 좁아지는 동안 화면 밖으로 나갑니다.
          await new Promise((r) => setTimeout(r, (reducedMotion ? 0 : WIDTH_MS) + 120));
          const dx = Math.min(back.dx, physical(Math.max(0, -grew)));
          if (dx > 0) await moveWindow(dx, 0);
        }

        const at = await windowAt();
        const [dx, dy] = [back.dx + from.x - at.x, back.dy + from.y - at.y];
        if (dx > 0 || dy > 0) lent = { x: at.x, y: at.y, dx, dy };
      })
      .catch((err) => console.error('쪽을 넘기지 못했습니다', err)));
  }

  /** 쪽을 바꾸고, 아래로 넘치는 만큼 올립니다. 늘어난 높이까지만입니다 */
  async function showPage(next: number, lentY: number) {
    // 기둥 높이는 미끄러지지만 style에는 끝난 뒤의 값이 바로 적힙니다
    const tall = () =>
      parseFloat(panel?.querySelector<HTMLElement>('.column')?.style.height ?? '') || 0;
    const before = tall();
    pageWanted = next;
    await tick();
    const grew = (tall() - before) * (view.zoom || 1);
    if (grew < 0) {
      const dy = Math.min(lentY, physical(-grew));
      if (dy > 0) await moveWindow(0, dy);
      return;
    }
    const top = (window.screen as Screen & { availTop?: number }).availTop ?? 0;
    const over = window.screenY + lastH + grew - (top + (window.screen?.availHeight ?? 0));
    const up = Math.min(grew, over, window.screenY - top);
    if (up > 0) await moveWindow(0, -physical(up));
  }

  /** 설정을 여느라 올린 창. 올린 뒤의 자리와 올린 거리(물리 픽셀)입니다 */
  let raised: { x: number; y: number; dy: number } | null = null;

  /**
   * 설정은 위젯 아래로 펼쳐집니다. 위젯을 화면 아래쪽에 두면 설정이 화면 밖에
   * 놓여 누를 수 없으므로, 여는 동안만 창을 올리고 닫으면 놓아둔 자리로 내립니다.
   * 설정 안에서 배율을 바꿔 더 길어질 때도 다시 잽니다.
   */
  $effect(() => {
    const open = editing;
    void view.zoom;
    if (!inTauri) return;
    turning = turning
      .then(() => (open ? raiseForSettings() : lowerAfterSettings()))
      .catch((err) => console.error('설정에 맞춰 창을 옮기지 못했습니다', err));
  });

  async function raiseForSettings() {
    await tick();
    if (!editing || !panel) return;
    const top = (window.screen as Screen & { availTop?: number }).availTop ?? 0;
    const height = Math.ceil(panel.getBoundingClientRect().height + pendingReveal()) + PAD * 2;
    const over = window.screenY + height - (top + (window.screen?.availHeight ?? 0));
    const up = Math.min(over, window.screenY - top);
    if (up <= 0) return;

    const from = await windowAt();
    const before = raised && raised.x === from.x && raised.y === from.y ? raised.dy : 0;
    await moveWindow(0, -physical(up));
    const at = await windowAt();
    raised = { x: at.x, y: at.y, dy: before + from.y - at.y };
  }

  async function lowerAfterSettings() {
    const was = raised;
    raised = null;
    if (!was) return;
    await tick();
    const at = await windowAt();
    // 그 사이 사용자가 옮겼다면 옮긴 자리가 사용자의 자리입니다
    if (at.x === was.x && at.y === was.y) await moveWindow(0, was.dy);
  }

  async function leftClosed() {
    await edgeWork;
    while (leftOpen) await settled();
    await edgeWork;
  }

  async function windowAt() {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    return getCurrentWindow().outerPosition();
  }

  /** 자리를 읽고 쓰는 사이에 다른 이동이 끼면 한쪽이 지워지므로 한 줄로 세웁니다 */
  let moving: Promise<void> = Promise.resolve();

  function moveWindow(dx: number, dy: number): Promise<void> {
    const move = moving.then(async () => {
      const { getCurrentWindow, PhysicalPosition } = await import('@tauri-apps/api/window');
      const at = await windowAt();
      await getCurrentWindow().setPosition(new PhysicalPosition(at.x + dx, at.y + dy));
    });
    moving = move.catch(() => {});
    return move;
  }

  /** 설정 칸을 뺐으므로 키보드로도 같은 일을 할 수 있어야 합니다 */
  function nudgeWidth(e: KeyboardEvent) {
    const step = e.key === 'ArrowRight' ? 1 : e.key === 'ArrowLeft' ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const z = view.zoom || 1;
    const n = lanesForWidth(laneMetrics(Math.max(1, shownLanes + step)).width * z, roomRight());
    if (n !== shownLanes) setPerPage(n);
  }

  /** 위·아래 화살표로 높이를 바꿉니다. 한 번에 화면 픽셀 40 */
  function nudgeHeight(e: KeyboardEvent) {
    const step = e.key === 'ArrowDown' ? 40 : e.key === 'ArrowUp' ? -40 : 0;
    if (!step) return;
    e.preventDefault();
    setPanelHeight(shownHeight() + step);
  }

  const settingsBudget = $derived(Math.round((screenHeight * 0.3) / (view.zoom || 1)));

  /** 팝오버 아래 숨 쉴 자리. 창 모서리에 딱 붙으면 잘린 것처럼 보입니다 */
  const SHEET_MARGIN = 10;

  let openSheet = $state<HTMLElement | null>(null);
  let spacer: HTMLElement | undefined = $state();
  let reserve = $state(0);

  $effect(() => {
    const sheet = openSheet;
    const anchor = spacer;
    if (!sheet || !anchor) {
      reserve = 0;
      return;
    }

    /**
     * getBoundingClientRect는 배율이 곱해진 화면 픽셀을 돌려주는데, spacer는
     * 배율이 걸린 패널 *안에* 있어서 지정한 높이에 배율이 한 번 더 곱해집니다.
     * 나눠 주지 않으면 150%에서 필요한 자리의 1.5배를 잡아 창 아래가 텅 빕니다.
     */
    const measure = () => {
      const scale = view.zoom || 1;
      const over = (sheet.getBoundingClientRect().bottom - anchor.getBoundingClientRect().top) / scale;
      reserve = over > 0 ? Math.ceil(over) + SHEET_MARGIN : 0;
    };

    // 붙자마자 한 번, 다음 프레임에 한 번 더 잽니다. 첫 프레임에는 달력이
    // 아직 자리를 잡는 중이라 몇 px 작게 잡히는 때가 있습니다.
    measure();
    const frame = requestAnimationFrame(measure);

    // 달을 넘기면 주 수가 바뀌어 달력 높이가 변합니다
    const observer = new ResizeObserver(measure);
    observer.observe(sheet);
    return () => {
      cancelAnimationFrame(frame);
      observer.disconnect();
    };
  });

  $effect(() => {
    const mq = window.matchMedia('(prefers-reduced-motion: reduce)');
    reducedMotion = mq.matches;
    const on = () => (reducedMotion = mq.matches);
    mq.addEventListener('change', on);
    return () => mq.removeEventListener('change', on);
  });

  /**
   * 창은 숨은 채로 떠서, 내용에 맞는 크기를 잡은 뒤에 나타납니다.
   *
   * tauri.conf.json의 620×520은 창이 태어나는 크기일 뿐 맞는 크기가 아닙니다.
   * 실제 크기는 할 일이 몇 개인지, 배율이 얼마인지에 달려 있어서 설정 파일이
   * 미리 알 수 없습니다. 보이는 채로 띄우면 저장된 데이터를 읽어 오는 동안
   * 620×520에 눌린 화면이 먼저 보이고, 그게 "처음 켜면 잘려 보인다"의 정체입니다.
   */
  let revealed = false;

  async function revealWindow() {
    if (revealed || !inTauri) return;
    revealed = true;
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    await getCurrentWindow().show();
  }

  /** Svelte가 DOM을 갱신하고 브라우저가 배치를 끝낼 때까지 기다립니다 */
  const settled = () =>
    new Promise<void>((resolve) =>
      requestAnimationFrame(() => requestAnimationFrame(() => resolve()))
    );

  $effect(() => {
    void init()
      .then(seedIfEmpty)
      .then(settled)
      .then(fitWindow)
      .then(settleWideLanes)
      .catch((err) => console.error('첫 배치 실패', err))
      // 크기를 못 맞췄더라도 창은 반드시 보여야 합니다.
      // 잘려 보이는 편이 안 보이는 것보다 낫습니다.
      .finally(revealWindow);

    return startClock();
  });

  // 구독한 캘린더를 주기적으로 받아 옵니다
  $effect(() => startCalendarPolling());

  // Ctrl+휠로 배율을 바꿉니다. 브라우저에서 몸에 밴 동작이라 설명이 필요 없습니다.
  $effect(() => {
    const on = (e: WheelEvent) => {
      if (!e.ctrlKey && !e.metaKey) return;
      e.preventDefault();
      nudgeZoom(e.deltaY < 0 ? 1 : -1);
    };
    window.addEventListener('wheel', on, { passive: false });
    return () => window.removeEventListener('wheel', on);
  });

  $effect(() => {
    const onFocus = () => (focused = true);
    const onBlur = () => (focused = false);
    window.addEventListener('focus', onFocus);
    window.addEventListener('blur', onBlur);
    return () => {
      window.removeEventListener('focus', onFocus);
      window.removeEventListener('blur', onBlur);
    };
  });

  // 브라우저 개발용. Tauri에서는 아래 전역 단축키가 같은 일을 합니다.
  $effect(() => {
    const on = (e: KeyboardEvent) => {
      if (e.key === 'n' && (e.ctrlKey || e.metaKey)) {
        e.preventDefault();
        quickAdd?.focus();
      }
      // Esc는 안쪽부터 벗깁니다. 달력이나 시각 목록이 열려 있으면 QuickAdd가
      // 먼저 그것을 닫고, 여기까지 올라오면 수정 모드를 놓습니다.
      if (e.key === 'Escape' && editTarget) {
        editTarget = null;
      }

      // 되돌리기는 Ctrl+Z여야 합니다. 다른 곳에서 몸에 밴 동작입니다.
      // 팝업이 떠 있는지와 무관하게, 스택에 남아 있으면 듣습니다.
      if (e.key === 'z' && (e.ctrlKey || e.metaKey) && undo.stack.length > 0) {
        e.preventDefault();
        void undoComplete();
      }

      if (!(e.ctrlKey || e.metaKey)) return;
      if (e.key === '=' || e.key === '+') {
        e.preventDefault();
        nudgeZoom(1);
      }
      if (e.key === '-') {
        e.preventDefault();
        nudgeZoom(-1);
      }
      if (e.key === '0') {
        e.preventDefault();
        setZoom(1);
      }
    };
    window.addEventListener('keydown', on);
    return () => window.removeEventListener('keydown', on);
  });

  // 전역 단축키(Ctrl+Alt+G)로 창이 떠오르면 입력칸에 커서를 둡니다.
  // 창만 띄우고 커서가 없으면 결국 클릭하러 가야 해서 반쪽짜리입니다.
  $effect(() => {
    if (!inTauri) return;
    let stop: (() => void) | undefined;
    void import('@tauri-apps/api/event').then(({ listen }) =>
      listen('gravitydue://focus-input', () => {
        // 이 단축키는 언제나 같은 상태를 보장합니다 — 빈 입력칸, 커서,
        // 추가 준비. 수정 중이었다면 놓습니다.
        //
        // 그러지 않으면 사용자는 새 할 일을 적는다고 믿으면서 기존 항목을
        // 덮어씁니다. 여기서 버리는 것은 아직 확정하지 않은 초안이지만,
        // 반대쪽에서 잃는 것은 이미 저장된 값입니다.
        editTarget = null;
        quickAdd?.focus();
      }).then((un) => {
        stop = un;
      })
    );
    return () => stop?.();
  });

  /**
   * 창을 내용에 맞춥니다.
   *
   * 위젯에서 스크롤은 최후의 수단입니다. 할 일을 하나 추가했다고 스크롤이
   * 생기면 전체를 한눈에 본다는 전제가 무너집니다. 그래서 기둥 높이가
   * 내용에 따라 변하고, 창이 그 크기를 따라갑니다.
   *
   * ---
   *
   * 창은 왼쪽 위를 붙들고 크기만 바꿉니다. 사용자가 놓아둔 자리는 사용자의
   * 것이고, 위젯이 스스로 옮겨 다니지 않습니다. 예외는
   * 셋입니다. 왼쪽 가장자리를 손으로 끌 때(openLeft), 배율이나 주제가 늘어 화면
   * 밖으로 나갈 때(pullOnScreen), 더 큰 쪽으로 넘겨 화면 밖으로 나갈 때(turnPage).
   *
   * 한때는 마감·반복 줄이 접히고 펴질 때 그만큼 창을 위아래로 옮겨 기둥을
   * 화면에 붙들어 두었습니다. 계산은 맞았지만 전제가 틀렸습니다 — 이 위젯을
   * 화면 꼭대기에 붙여 두면 창이 올라갈 자리가 없어 결국 기둥이 내려앉는데,
   * 그러면서 창 위치까지 건드립니다. 얻는 것 없이 잃기만 하는 자리가 있는
   * 겁니다.
   *
   * 게다가 자리에 따라 동작이 갈립니다. 가운데에 두면 기둥이 가만히 있고
   * 위에 두면 움직이는 물건은, 손이 기억할 규칙을 주지 못합니다. 위젯은
   * 눈보다 손이 먼저 아는 물건이라 그 일관성이 62px보다 값집니다.
   *
   * 그래서 헤더는 아래로 자랍니다. 기둥이 그만큼 밀려 내려가지만 200ms에
   * 걸쳐 미끄러지므로 튀지 않고, 창은 놓아둔 자리에 그대로 있습니다.
   */
  /** 마지막으로 창에 부탁한 크기. 같은 값을 두 번 보내지 않습니다 */
  let lastW = 0;
  let lastH = 0;

  /**
   * 마감·반복 줄이 다 펼쳐졌을 때의 높이.
   *
   * 처음에는 어림값으로 시작해 한 번 펼쳐 보고 실제 값으로 고칩니다. 조금
   * 넉넉해도 문제가 없습니다 — 창이 투명해서 남는 자리는 보이지 않습니다.
   */
  let revealFull = 72;

  /** 이 시각까지는 미끄러지는 중으로 봅니다 */
  let revealUntil = 0;
  let wasCompact: boolean | null = null;

  /**
   * 접힘이 실제로 바뀔 때만 시계를 겁니다.
   *
   * 처음 한 번에도 걸어 버리면 앱을 켜는 순간 창이 아직 없는 줄의 높이만큼
   * 더 커졌다가 줄어듭니다. 보이지는 않지만 켤 때마다 창을 두 번 잡는 셈입니다.
   *
   * 시계가 끝나면 창을 한 번 더 맞춰 줘야 합니다. 붙잡아 두는 동안은 창이
   * 실제 내용보다 큰데, 다 접히고 나면 패널 크기가 더는 변하지 않아 관찰자가
   * 울지 않습니다. 그래서 줄이라고 시키는 사람이 없고, 창은 한참 뒤 다른
   * 일로 리사이즈가 울릴 때에야 68px을 한꺼번에 줄입니다 — 닫히는 끝에서
   * 한 번 끊기는 것이 그것입니다. 여기서 제때 시키면 그 한 번이 사라집니다.
   */
  $effect(() => {
    const next = compact;
    const changed = wasCompact !== null && wasCompact !== next;
    wasCompact = next;
    if (!changed) return;

    const hold = (reducedMotion ? 0 : REVEAL_MS) + 80;
    revealUntil = performance.now() + hold;
    const timer = setTimeout(() => void requestFit(), hold + 16);
    return () => clearTimeout(timer);
  });

  /**
   * 폭이 미끄러지는 동안 창 폭을 붙잡아 둡니다. 마감·반복 줄과 같은 이유입니다.
   *
   * 폭 전환은 200ms 동안 패널 폭을 매 프레임 바꿉니다. 그대로 두면 창을
   * 열두 번쯤 리사이즈하고, 바탕화면에 깔린 투명 창이라 DWM이 따라오지 못해
   * 끊깁니다. 넓어질 때는 첫 프레임에 다 넓힌 크기로, 좁아질 때는 끝날 때까지
   * 지금 크기로 둡니다. 남는 자리는 투명해서 보이지 않습니다.
   */
  let widthHold = 0;
  let widthUntil = 0;
  let lanesBefore: number | null = null;

  $effect(() => {
    const next = pageLanes;
    // 레인 수 말고는 지켜보지 않습니다. 배율이나 패널이 바뀌었다고 다시 돌면
    // 걸어 둔 마무리 맞춤이 취소됩니다.
    return untrack(() => {
      const prev = lanesBefore;
      lanesBefore = next;
      if (prev === null || prev === next || !panel) return;

      const grow = (laneMetrics(next).width - laneMetrics(prev).width) * (view.zoom || 1);
      widthHold = panel.getBoundingClientRect().width + Math.max(0, grow);
      const hold = (reducedMotion ? 0 : WIDTH_MS) + 80;
      widthUntil = performance.now() + hold;
      void requestFit();
      const timer = setTimeout(() => void requestFit(), hold + 16);
      return () => clearTimeout(timer);
    });
  });

  /** 지금 패널에 딱 맞는 창 크기 */
  function panelSize() {
    const rect = panel?.getBoundingClientRect();
    return {
      width: Math.ceil(rect?.width ?? 0) + PAD * 2,
      height: Math.ceil(rect?.height ?? 0) + PAD * 2,
    };
  }

  /**
   * 넓어지면서 화면 오른쪽으로 나간 만큼 왼쪽으로 들입니다.
   *
   * 새로 넓어진 만큼까지만 옮깁니다. 원래 걸쳐 두었던 몫은 사용자가 둔 자리입니다.
   */
  async function pullOnScreen(grew: number) {
    const dx = Math.min(grew, spread - roomRight());
    if (!inTauri || dx <= 0) return;
    await moveWindow(-physical(dx), 0);
  }

  /** 폭이 656px에서 멈추던 때와 견줘 넓어진 만큼을 한 번만 들입니다 */
  async function settleWideLanes() {
    if (!inTauri || !(await firstWideLanes())) return;
    await pullOnScreen((laneMetrics(shownLanes).width - 656) * (view.zoom || 1));
  }

  /** 미끄러지는 중이라 아직 자라지 않은 마감·반복 줄의 높이 */
  function pendingReveal(): number {
    return panel && performance.now() < revealUntil
      ? Math.max(0, revealFull - revealSpace(panel))
      : 0;
  }

  async function fitWindow() {
    if (!inTauri || !panel) return;
    const { getCurrentWindow, LogicalSize } = await import('@tauri-apps/api/window');
    const rect = panel.getBoundingClientRect();

    /**
     * 미끄러지는 동안에는 창을 '다 펼친 크기'로 잡아 둡니다.
     *
     * slide는 레이아웃 높이를 매 프레임 바꿉니다. 그대로 두면 관찰자가 매
     * 프레임 울고 setSize가 매 프레임 나가서, 200ms 사이에 창을 열두 번쯤
     * 리사이즈합니다. 투명하고 항상 맨 아래에 깔리는 창이라 그때마다 DWM이
     * 다시 합성하는데, 그게 따라오지 못해 애니메이션이 끊깁니다.
     *
     * 아직 안 자란 만큼을 미리 더해 두면 첫 프레임에 최종 크기가 되고, 그
     * 뒤로는 같은 값이라 아래 '같은 크기면 안 보낸다'에 걸려 IPC가 아예 나가지
     * 않습니다. 창 리사이즈는 전환당 한 번입니다.
     *
     * 남는 자리는 보이지 않습니다 — 창은 투명하고 패널은 위에 붙어 있어서,
     * 늘어난 만큼은 아래쪽 빈 공간이 됩니다.
     */
    const revealNow = revealSpace(panel);
    if (performance.now() >= revealUntil && revealNow > 0) revealFull = revealNow;

    const pending = pendingReveal();
    const held = performance.now() < widthUntil ? widthHold : 0;
    const width = openWidth || Math.ceil(Math.max(rect.width, held)) + PAD * 2;
    const height = Math.ceil(rect.height + pending) + PAD * 2;

    // 같은 크기면 부르지 않습니다. IPC 한 번이 프레임 하나보다 비쌉니다.
    if (width === lastW && height === lastH) return;
    lastW = width;
    lastH = height;

    try {
      await getCurrentWindow().setSize(new LogicalSize(width, height));
    } catch (err) {
      lastW = 0;
      lastH = 0;
      // 조용히 지나가면 창이 내용과 어긋난 채로 남고, 사용자는 위젯 주위에
      // 설명 없는 여백을 봅니다. 무엇을 요청했는지까지 함께 적습니다 —
      // 실패했다는 사실만으로는 요청한 크기가 틀렸는지 창이 거부한 것인지
      // 갈리지 않습니다.
      console.error(`창 크기 ${width}x${height} 맞추기 실패`, err);
    }
  }

  /**
   * 패널 크기를 직접 관찰합니다.
   *
   * 어떤 상태가 바뀌면 창을 다시 맞출지 일일이 나열하면 반드시 빠뜨립니다.
   * 실제로 주제 편집을 열 때 높이가 변하는데도 창이 따라오지 않았습니다.
   * 크기 변화 자체를 신호로 삼으면 원인이 무엇이든 놓치지 않습니다.
   */
  /**
   * 한 프레임에 한 번만, 그리고 겹치지 않게 맞춥니다.
   *
   * 마감·반복 줄이 미끄러지는 200ms 동안 패널 높이가 매 프레임 바뀌므로
   * 관찰자도 매 프레임 웁니다. 울 때마다 새 프레임을 잡으면 한 프레임에 여러
   * 번 맞추게 되고, fitWindow는 창 위치를 읽고 쓰는 비동기 작업이라 겹쳐
   * 돌면 앞선 것이 읽어 둔 위치가 이미 옛것이 됩니다 — 그러면 창이 조금씩
   * 어긋나게 밀립니다.
   *
   * 프레임당 한 번으로 묶고, 도는 중에 또 부탁이 오면 끝난 뒤 한 번 더
   * 돕니다. 마지막 부탁이 반드시 반영되면서 겹치지는 않습니다.
   */
  let fitQueued = false;
  let fitting = false;
  let fitAgain = false;

  async function requestFit() {
    if (fitting) {
      fitAgain = true;
      return;
    }
    fitting = true;
    try {
      do {
        fitAgain = false;
        await fitWindow();
      } while (fitAgain);
    } finally {
      fitting = false;
    }
  }

  $effect(() => {
    if (!inTauri || !panel) return;
    const observer = new ResizeObserver(() => {
      if (fitQueued) return;
      fitQueued = true;
      requestAnimationFrame(() => {
        fitQueued = false;
        void requestFit();
      });
    });
    observer.observe(panel);
    return () => observer.disconnect();
  });

  /**
   * 처음 켠 화면을 안내로 채웁니다.
   *
   * 예전에는 그럴듯한 가짜 할 일을 넣었습니다. 그런데 이 위젯에서 카드의
   * 자리는 시간에 대한 주장입니다 — "발표 자료 준비 2일 뒤"는 읽는 사람의
   * 일정에 대해 거짓을 말합니다. 사용자는 매번 "내가 이걸 적었나"를 판단해야
   * 했습니다.
   *
   * 안내 카드는 자기가 서 있는 자리를 설명하므로 그 주장이 참입니다. 24시간
   * 안쪽 카드는 정말로 24시간 안쪽에 있고, 기한 지난 카드는 정말로 지났습니다.
   *
   * 문구는 명사로 끝냅니다. 진짜 할 일 제목이 그렇게 생겼기 때문입니다.
   * 그리고 '대기'나 '활주로' 같은 말은 쓰지 않습니다 — 그건 우리가 설계하며
   * 붙인 이름이지 사용자가 화면에서 볼 수 있는 것이 아닙니다. 보이는 것으로만
   * 씁니다: 맨 아래, 왼쪽 동그라미, 우클릭.
   *
   * 레인 폭이 158px이라 제목에 쓸 수 있는 것은 114px, 한글 여덟 자
   * 남짓입니다. 처음 보는 안내가 잘리면 뜻을 짐작해야 하므로 그 안에 들게
   * 적습니다.
   */
  async function seedIfEmpty() {
    if (store.tasks.length > 0) return;
    if (await wasSeeded()) return;
    await markSeeded();

    const now = Date.now();
    // 휠 확대는 Windows가 Ctrl, macOS가 ⌘입니다. 안내가 자기 화면에서 통하지
    // 않으면 안내가 아니라 혼란입니다.
    const zoomKey = isMac ? '⌘' : 'Ctrl';

    // 예시는 '지금 있는 주제'에 넣습니다. 예전에는 씨앗 주제의 id를 글자로
    // 적어 뒀는데, 그러면 그 주제를 지운 사람에게 예시 카드가 없는 주제로
    // 들어가 화면에 안 뜹니다 — 처음 켠 사람에게 빈 위젯을 보여 주는 셈입니다.
    const first = store.categories[0].id;
    const second = store.categories[1]?.id ?? first;

    const demo: NewTask[] = [
      // 아래 둘은 그 구역에 실제로 서야 문구가 참이 됩니다.
      { title: '기한이 지난 할 일', due: now - 4 * MS_HOUR, categoryId: second },
      { title: '24시간 이내 마감', due: now + 3 * MS_HOUR, categoryId: first },
      // 이 카드가 나머지를 치우는 도구입니다. 쓰이면서 자기도 사라집니다.
      { title: '우클릭: 수정·삭제', due: now + 48 * MS_HOUR, categoryId: first },
      { title: '동그라미: 완료', due: now + 144 * MS_HOUR, categoryId: second },
      { title: '설정: 주제 편집', due: now + 216 * MS_HOUR, categoryId: first },
      { title: '외부 캘린더 연동', due: now + 384 * MS_HOUR, categoryId: second },
      { title: `${zoomKey}+휠: 크기 조절`, due: now + 624 * MS_HOUR, categoryId: first },
    ];
    for (const t of demo) await addTask(t);
  }


  /**
   * 마감·반복 줄을 펼쳐야 하는가.
   *
   * 손을 댔거나, 설정이 열려 있거나, 고치는 중인 카드가 있을 때입니다.
   * 뒤의 둘을 빼면 안 됩니다 — 설정을 열어 둔 채 마우스를 치우거나, 카드를
   * 고치다 다른 창을 잠깐 보면, 방금 정한 마감과 반복이 눈앞에서 사라집니다.
   *
   * 전역 단축키(Ctrl+Alt+G)는 따로 다룰 것이 없습니다. 그게 입력칸에 커서를
   * 두므로 focused가 켜지고, 그러면 여기가 저절로 펼쳐집니다.
   */
  const wantsRows = $derived(interacting || editing || editTarget !== null);

  /** 펼치고 접는 데 걸리는 시간. 창이 그만큼 따라 움직입니다 */
  const REVEAL_MS = 200;

  /**
   * 접는 데는 뜸을 들입니다.
   *
   * 펼치는 것은 즉시입니다 — 손을 올렸는데 기다리게 하면 굼떠 보입니다.
   * 접는 쪽만 늦춥니다. 위젯 위를 스쳐 지나가거나, 입력칸에서 칩으로 손을
   * 옮기다 잠깐 바깥을 지나는 일이 흔한데, 그때마다 줄이 닫혔다 열리면
   * 창까지 따라 움직여서 어지럽습니다.
   */
  const HIDE_DELAY_MS = 320;

  let showRows = $state(false);

  $effect(() => {
    if (wantsRows) {
      showRows = true;
      return;
    }
    const timer = setTimeout(() => (showRows = false), HIDE_DELAY_MS);
    return () => clearTimeout(timer);
  });

  const compact = $derived(!showRows);

  const sorted = $derived([...store.categories].sort((a, b) => a.order - b.order));

  /** 지금 보이는 레인 수. 주제 수와 화면 폭을 넘지 않습니다 */
  const shownLanes = $derived(
    Math.max(1, Math.min(view.perPage, screenLanes, sorted.length || 1))
  );

  /** 보려는 쪽과, 그 쪽에 놓인 레인 수. 위젯의 폭은 뒤의 것이 정합니다 */
  let pageWanted = $state(0);
  const pageLanes = $derived(lanesOnPage(sorted.length, shownLanes, pageWanted));
</script>

<main
  class:desktop={!inTauri}
  class:active={interacting}
  class:from-right={leftOpen}
  style:padding="{PAD}px"
  style:--pad="{PAD}px"
  style:--backdrop={theme.surface.backdrop}
  style:--backdrop-edge={theme.surface.backdropEdge}
  onmouseenter={() => (hovering = true)}
  onmouseleave={() => (hovering = false)}
>
  <!-- 배율은 창 크기가 아니라 여기서 정합니다. zoom은 transform과 달리 레이아웃
       단계에 반영되므로 마감선·축선 같은 1px 선이 축소에서 사라지지 않습니다. -->
  <div class="panel" bind:this={panel} style:zoom={view.zoom} style:--z={view.zoom || 1}>
    <!-- 배경판을 별도 레이어로 둡니다. background 색을 직접 전환하면 투명 창에서
         매끄럽지 않은데, opacity는 GPU 합성이라 확실히 부드럽습니다.
         창이 아니라 패널에 붙입니다. 폭을 줄일 때 창은 애니메이션이 끝날 때까지
         넓게 붙들고 있다가 한 번에 줄어드는데, 판이 창을 따르면 그 순간 뚝 끊겨
         보입니다. 패널을 따르면 칸과 함께 부드럽게 줄어듭니다. -->
    <div class="backdrop" aria-hidden="true"></div>
    <div class="dragbar" data-tauri-drag-region={inTauri ? true : undefined}>
      <!--
        로고에 색을 쓰지 않습니다.
        이 위젯에서 색은 마감 하나를 뜻합니다. 주제에 색을 안 준 이유가 그것인데
        ("이 색이 급하다는 뜻인지 주제라는 뜻인지 헷갈립니다") 로고에도 같은 말이
        적용됩니다. 게다가 예전 로고의 주황(#E8913C)은 긴급도 램프의 '곧'과 '임박'
        사이에 있는 색이었습니다 — 절대 급함을 뜻하면 안 되는 자리가 급함의 색을
        입고 있었던 셈입니다.

        나누지도 않습니다. 한때 두 낱말이 읽히도록 밝기를 갈랐지만, 이름의
        말장난은 README 첫 줄이 설명하지 로고가 하는 일이 아닙니다. 12px 끌기
        막대의 라벨은 아무도 들여다보지 않고, 거기서의 미묘한 차이는 의도가
        아니라 렌더링 사고처럼 보입니다.

        조용한 게 이 위젯의 일입니다. 이름은 그냥 이름으로 둡니다.
      -->
      <span class="brand" data-tauri-drag-region={inTauri ? true : undefined}>
        <!--
          앱 아이콘과 같은 구조지만 작은 크기용으로 다시 그린 것입니다.

          아이콘 쪽은 투명도로 깊이를 줍니다 — 먼 것은 흐리고 지나간 것은 더
          흐립니다. 그런데 12px에서는 막대 하나가 1.1픽셀이라, 거기에 0.38을
          곱하면 잉크가 반 픽셀도 안 남아 사라집니다.

          그래서 여기서는 전부 불투명하게 두고 막대를 두껍게 그립니다. 깊이는
          포기하고 실루엣을 얻습니다 — 이 크기에서 사람이 읽는 것은 구조가
          아니라 모양이고, 뜻은 아이콘 크기에서 전해지면 됩니다.

          currentColor를 쓰므로 글자 색이 바뀌면 같이 바뀝니다.
        -->
        <svg class="mark" viewBox="0 0 100 100" aria-hidden="true">
          <g transform="translate(0 1.5)">
            <rect x="24" y="8" width="52" height="13" rx="6" />
            <rect x="24" y="33" width="52" height="13" rx="6" />
            <rect x="8" y="52" width="84" height="16" rx="8" />
            <rect x="24" y="76" width="52" height="13" rx="6" />
          </g>
        </svg>
        GRAVITYDUE
      </span>

      <!--
        버튼 하나만 둡니다. 75% 배율에서 위젯이 300px까지 좁아지는데
        GRAVITYDUE에 버튼이 둘이면 붐빕니다. 배율 조절도 패널 안으로 옮겼습니다 —
        '주제 편집'이라는 이름 아래 주제 아닌 것들이 들어가면 이름이 거짓말이 되므로
        버튼은 '설정'이고, 갈래는 패널 안에서 나눕니다.
      -->
      <button
        class="edit-toggle"
        class:on={editing}
        aria-pressed={editing}
        title={editing ? '설정 닫기' : '설정'}
        onclick={() => (editing = !editing)}
      >
        {editing ? '닫기' : '설정'}
      </button>
    </div>

    <QuickAdd
      bind:this={quickAdd}
      categories={sorted}
      bind:categoryId
      bind:openSheet
      now={store.now}
      onAdd={(t) => watch(addTask(t), t.title)}
      editing={editTarget}
      onEdit={commitEdit}
      onCancelEdit={() => (editTarget = null)}
      {compact}
      revealMs={reducedMotion ? 0 : REVEAL_MS}
    />


    <Column
      tasks={store.tasks}
      categories={sorted}
      now={store.now}
      {reducedMotion}
      budget={columnBudget}
      zoom={view.zoom}
      perPage={shownLanes}
      {pageWanted}
      onTurn={(page) => void turnPage(page)}
      {settleDelay}
      heldId={editTarget?.id ?? null}
      onToggle={onComplete}
      onMenu={(task, x, y) => (menu = { task, x, y })}
    />

    {#if editing}
      <SettingsPanel
        categories={sorted}
        tasks={store.tasks}
        zoom={view.zoom}
        zoomSteps={ZOOM_STEPS}
        onAdd={() => addCategory()}
        onRename={renameCategory}
        onMove={moveCategory}
        onRemove={removeCategory}
        onZoom={nudgeZoom}
        {settings}
        onSettings={patchSettings}
        calendars={calendars.list}
        onAddCalendar={addCalendar}
        onAddTopic={(name) => addCategory(name)}
        onRemoveCalendar={(id) => watch(removeCalendar(id), '캘린더 연결 해제')}
        onSyncCalendars={() => void syncCalendars()}
        onExport={exportBackup}
        onReadBackup={readBackupFile}
        onImport={takeBackup}
        maxHeight={settingsBudget}
        zoomFactor={view.zoom}
      />
    {/if}

    {#if recovery}
      <div class="undo failed">
        <span class="done-title wrap"
          >{recovery === 'restored'
            ? '저장 파일이 손상되어 마지막 백업으로 복구했습니다. 최근 변경 내용이 빠졌을 수 있습니다.'
            : '저장 파일이 손상되어 할 일을 불러오지 못했습니다. 손상된 파일은 앱 데이터 폴더에 남아 있습니다.'}</span
        >
        <button class="dismiss" aria-label="닫기" onclick={() => (recovery = null)}>✕</button>
      </div>
    {/if}

    {#if available}
      <div class="undo notice">
        <span class="done-title">새 버전 v{available}</span>
        <button
          disabled={installing}
          onclick={() => {
            installing = true;
            void installUpdate().catch((err) => {
              installing = false;
              flash(`v${available}`, 'update', explainUpdateError(reasonOf(err)));
            });
          }}>{installing ? '업데이트 중…' : '업데이트'}</button
        >
        <button class="dismiss" aria-label="닫기" onclick={() => (available = null)}>✕</button>
      </div>
    {/if}

    {#if toast}
      <div class="undo" class:failed={toast.why !== undefined}>
        <span class="done-title">{TOAST_LABEL[toast.kind]} · {toast.title}</span>
        {#if toast.why !== undefined}
          <!-- 되돌릴 것이 없습니다. 아무 일도 안 일어났으니까요.
               대신 이유를 적습니다 — 이 화면 한 장이 곧 신고 자료입니다. -->
          <span class="why" title={toast.why}>{toast.why}</span>
        {:else}
          <button onclick={() => void undoComplete()}>되돌리기 <kbd>{MOD_LABEL}Z</kbd></button>
        {/if}
      </div>
    {/if}

    <!-- 열린 팝오버가 창 밖으로 잘리지 않도록 잡아 두는 자리 -->
    <div class="reserve" bind:this={spacer} style:height="{reserve}px" aria-hidden="true"></div>

    <!--
      아래 가장자리 손잡이. 창에 테두리가 없으니 직접 답니다.
      평소에는 보이지 않다가 손이 올라오면 나타납니다 — 늘 보이면 위젯이
      아니라 창처럼 보이고, 이 위젯은 바탕화면의 일부처럼 있어야 합니다.
    -->
    <div
      class="grip"
      class:on={dragging}
      role="slider"
      aria-orientation="vertical"
      aria-label="위젯 최대 높이. 두 번 클릭하면 기본값"
      aria-valuenow={Math.round(panelScreenHeight)}
      aria-valuemin={theme.layout.minColumnHeight}
      aria-valuemax={Math.round(screenHeight * theme.layout.maxHeightCap)}
      tabindex="0"
      onpointerdown={grabHeight}
      onkeydown={nudgeHeight}
      ondblclick={() => setPanelHeight(null)}
    >
      <span class="bar"></span>
    </div>

    <!--
      오른쪽 가장자리 손잡이. 한 화면에 보이는 주제 수를 정합니다.
      안내 말풍선(title)은 달지 않습니다 — OS 기본 말풍선이라 모양을 고칠 수
      없고, 위젯 위에 회색 상자가 뜨는 것이 위젯보다 더 눈에 띕니다.
    -->
    <div
      class="side-grip"
      class:on={widening === 'right'}
      role="slider"
      aria-orientation="horizontal"
      aria-label="한 화면에 보이는 주제 수. 두 번 클릭하면 기본값"
      aria-valuenow={shownLanes}
      aria-valuemin={1}
      aria-valuemax={theme.layout.maxTopicsPerPage}
      tabindex="0"
      onpointerdown={grabWidth}
      onkeydown={nudgeWidth}
      ondblclick={() => setPerPage(theme.layout.topicsPerPage)}
    >
      <span class="bar"></span>
    </div>

    <!-- 왼쪽 손잡이. 같은 값을 마우스로만 바꿉니다 — 키보드와 화면 읽기는
         오른쪽 것 하나로 충분하고, 둘 다 잡히면 같은 조절이 두 번 읽힙니다.
         macOS에서는 확인하지 못해 띄우지 않습니다. -->
    {#if canDragLeft}
      <div
        class="side-grip left"
        class:on={widening === 'left'}
        role="presentation"
        aria-hidden="true"
        onpointerdown={grabLeft}
        ondblclick={resetLeft}
      >
        <span class="bar"></span>
      </div>
    {/if}
  </div>
</main>

<!-- 메뉴는 main 밖에 둡니다. 안에 두면 clip-path와 overflow가 걸린 구역들
     안쪽에서 열려 잘립니다. 어차피 커서 좌표에 붙는 물건이라 자리도 자유롭습니다. -->
{#if menu}
  <CardMenu
    task={menu.task}
    x={menu.x}
    y={menu.y}
    onEdit={startEdit}
    onDelete={onDelete}
    {onEndRepeat}
    {onSkip}
    onClose={() => (menu = null)}
  />
{/if}

<style>
  main {
    min-height: 100vh;
    display: flex;
    align-items: flex-start;
    /* 폭이 바뀌는 동안 창이 패널보다 넓습니다. 가운데에 두면 그동안 위젯이
       옆으로 밀렸다 돌아옵니다. */
    justify-content: flex-start;
    /* 위젯에서 스크롤은 최후의 수단입니다. 창이 내용에 맞춰지므로 필요 없습니다 */
    overflow: hidden;
    position: relative;
  }

  main.from-right {
    justify-content: flex-end;
  }

  /* 조작 중에는 위젯 뒤에 판을 깝니다. 카드 표면만 진하게 하면 카드 사이로
     배경화면이 그대로 비쳐 오히려 산만합니다. */
  /* 패널 안에 있어 zoom을 함께 받으므로, 화면에서 늘 같은 여백·모서리가 되도록
     배율로 나눕니다. z-index -1은 패널의 쌓임 맥락 안에서 내용 뒤에 깔립니다. */
  .backdrop {
    position: absolute;
    inset: calc(var(--pad) / var(--z) * -1);
    z-index: -1;
    border-radius: calc(18px / var(--z));
    background: linear-gradient(165deg, var(--backdrop-edge), var(--backdrop));
    border: calc(1px / var(--z)) solid rgba(255, 255, 255, 0.09);
    opacity: 0;
    pointer-events: none;
    /* 나갈 때. 천천히 물러나야 잔상이 남고 전환이 부드럽게 느껴집니다 */
    transition: opacity 0.42s cubic-bezier(0.33, 0, 0.67, 1);
  }

  main.active .backdrop {
    opacity: 1;
    /* 들어올 때. 손을 올린 즉시 반응해야 조작감이 붙습니다 */
    transition: opacity 0.13s cubic-bezier(0.3, 0, 0.2, 1);
  }

  @media (prefers-reduced-motion: reduce) {
    .backdrop {
      transition: none;
    }
  }

  /* 브라우저 개발용 가짜 바탕화면. Tauri에서는 창이 투명해야 하므로 뺍니다 */
  .desktop {
    align-items: center;
    justify-content: center;
    background:
      radial-gradient(680px 420px at 12% -5%, rgba(90, 80, 190, 0.34), transparent 62%),
      radial-gradient(560px 400px at 96% 108%, rgba(20, 120, 130, 0.28), transparent 60%),
      linear-gradient(160deg, #171a26 0%, #0d0f17 55%, #12111c 100%);
  }

  .panel {
    display: inline-flex;
    flex-direction: column;
    gap: 14px;
    /* 배경판(.backdrop)의 기준이자, 그것을 내용 뒤에 가두는 쌓임 맥락입니다 */
    position: relative;
    z-index: 1;
  }


  /* 눈에 띄어야 합니다. 주제가 하드코딩처럼 보이면 사용자는 자기 용도로
     바꿀 수 있다는 걸 아예 모르고 지나갑니다. */
  /* 패널의 flex gap이 빈 자리에도 붙으므로 그만큼 되돌립니다.
     자리를 잡지 않은 평소에 14px이 그냥 낭비되면 안 됩니다. */
  .reserve {
    flex: none;
    margin-top: -14px;
  }

  /* 세 손잡이는 패널 바깥, 창 여백(PAD) 안에 걸칩니다. 카드를 가리지 않고,
     패널 안에 자리를 따로 차지하지 않습니다. 가장자리에 붙어 있어야
     '가장자리'로 읽힙니다. */
  .grip {
    position: absolute;
    left: 0;
    right: 0;
    bottom: -11px;
    height: 10px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: ns-resize;
    touch-action: none;
  }

  .bar {
    width: 44px;
    height: 3px;
    border-radius: 2px;
    background: rgba(255, 255, 255, 0.22);
    opacity: 0;
    transition: opacity 140ms ease;
  }

  .grip:hover .bar,
  .grip.on .bar {
    opacity: 1;
  }

  .grip.on .bar,
  .side-grip.on .bar {
    background: rgba(255, 255, 255, 0.4);
  }

  .grip:focus-visible .bar,
  .side-grip:focus-visible .bar {
    opacity: 1;
  }

  .grip:focus-visible,
  .side-grip:focus-visible {
    outline: none;
  }

  .side-grip {
    position: absolute;
    top: 0;
    bottom: 0;
    right: -11px;
    width: 10px;
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: ew-resize;
    touch-action: none;
  }

  .side-grip.left {
    right: auto;
    left: -11px;
  }

  .side-grip .bar {
    width: 3px;
    height: 44px;
  }

  .side-grip:hover .bar,
  .side-grip.on .bar {
    opacity: 1;
  }

  /**
   * 오른쪽 끝에 붙습니다. 눈에 띄어야 합니다 — 주제가 하드코딩처럼 보이면
   * 사용자는 자기 용도로 바꿀 수 있다는 걸 아예 모르고 지나갑니다.
   */
  .edit-toggle {
    margin-left: auto;
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    color: rgba(255, 255, 255, 0.72);
    background: rgba(255, 255, 255, 0.08);
    border: 1px solid rgba(255, 255, 255, 0.2);
    border-radius: 8px;
    padding: 5px 12px;
    cursor: pointer;
  }

  .edit-toggle:hover {
    color: #fff;
    background: rgba(255, 255, 255, 0.16);
    border-color: rgba(255, 255, 255, 0.45);
  }

  .edit-toggle.on {
    color: #cfcbff;
    border-color: rgba(160, 150, 255, 0.55);
    background: rgba(90, 80, 190, 0.28);
  }

  .undo {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 7px 11px;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.08);
    border: 1px solid rgba(255, 255, 255, 0.14);
  }

  /* 실패는 다른 색으로 섭니다. 완료·삭제 팝업과 같은 모양이면 성공한 줄 압니다 */
  .undo.failed {
    background: rgba(190, 90, 70, 0.16);
    border-color: rgba(255, 150, 120, 0.4);
  }

  .undo.failed .done-title {
    color: rgba(255, 190, 170, 0.9);
  }

  .why {
    flex: 1 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    text-align: right;
    font-size: 11px;
    color: rgba(255, 190, 170, 0.62);
    white-space: nowrap;
  }

  .done-title {
    flex: 1;
    min-width: 0;
    font-size: 12px;
    color: rgba(255, 255, 255, 0.72);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .done-title.wrap {
    white-space: normal;
    line-height: 1.45;
  }

  .undo button {
    flex: none;
    font: inherit;
    font-size: 12px;
    font-weight: 600;
    color: #cfcbff;
    background: rgba(90, 80, 190, 0.32);
    border: 1px solid rgba(160, 150, 255, 0.45);
    border-radius: 7px;
    padding: 4px 10px;
    cursor: pointer;
  }

  .undo button:hover {
    background: rgba(90, 80, 190, 0.5);
  }

  /* 팝업은 7초 뒤 사라지지만 Ctrl+Z는 계속 듣습니다.
     그 사실을 알 방법이 여기 적어두는 것 말고는 없습니다. */
  /* 되돌리기 팝업과 같은 자리, 같은 모양. 다만 재촉하지 않도록 색은 씁니다 */
  .notice {
    border-color: rgba(160, 150, 255, 0.35);
  }

  .dismiss {
    padding: 4px 8px !important;
    color: rgba(255, 255, 255, 0.6) !important;
    background: transparent !important;
    border-color: transparent !important;
  }

  .dismiss:hover {
    color: #fff !important;
  }

  .undo kbd {
    font-family: 'Cascadia Code', Consolas, ui-monospace, monospace;
    font-size: 10px;
    font-weight: 500;
    opacity: 0.65;
    margin-left: 3px;
  }

  .dragbar {
    display: flex;
    align-items: center;
    height: 28px;
    cursor: grab;
    /* 끌기 영역이 넓어야 잡기 쉽습니다. 위젯은 자주 옮기게 되니까요 */
    margin: -4px -4px -6px;
    padding: 0 4px;
  }

  .dragbar:active {
    cursor: grabbing;
  }

  .brand {
    display: flex;
    align-items: center;
    gap: 6px;
    font-family: 'Cascadia Code', Consolas, ui-monospace, monospace;
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.16em;
    user-select: none;
  }

  /* 끌기는 부모가 받습니다. 마크가 그 위에 얹혀 있으면 여기를 잡았을 때
     창이 안 움직이므로, 마우스를 통과시킵니다. */
  .mark {
    width: 12px;
    height: 12px;
    flex: none;
    fill: currentColor;
    pointer-events: none;
  }






</style>
