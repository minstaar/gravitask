<script lang="ts">
  import { reasonOf } from '../log';
  import { isMac } from '../platform';
  import { theme } from '../theme';
  import {
    checkUpdate,
    explainUpdateError,
    installUpdate,
    isAutostartOn,
    isStoreApp,
    onUpdateProgress,
    setAutostart,
    setShortcut,
    shortcutStatus,
  } from '../system';
  import { heldKeys, readCombo, SHORTCUT_RULE, type ShortcutStatus } from '../shortcut';
  import type { Backup, Merged } from '../backup';
  import type { Settings } from '../settings';
  import type { Subscription } from '../subscriptions';
  import type { Category, Task } from '../types';

  let {
    categories,
    tasks,
    zoom,
    zoomSteps,
    onAdd,
    onRename,
    onMove,
    onRemove,
    onZoom,
    settings,
    onSettings,
    calendars,
    onAddCalendar,
    onAddTopic,
    onRemoveCalendar,
    onSyncCalendars,
    onExport,
    onReadBackup,
    onImport,
    maxHeight,
    zoomFactor = 1,
  }: {
    categories: Category[];
    tasks: Task[];
    zoom: number;
    zoomSteps: number[];
    onAdd: () => void;
    onRename: (id: string, name: string) => void;
    onMove: (id: string, delta: number) => void;
    onRemove: (id: string) => void;
    /** delta는 -1(축소) 또는 +1(확대) */
    onZoom: (delta: number) => void;
    settings: Settings;
    onSettings: (patch: Partial<Settings>) => void;
    calendars: Subscription[];
    onAddCalendar: (url: string, categoryId: string) => Promise<void>;
    /** 새 주제를 만들고 그 id를 돌려줍니다 */
    onAddTopic: (name: string) => string;
    /** 이 PC에 저장한 주소까지 지웠으면 true */
    onRemoveCalendar: (id: string) => Promise<boolean>;
    onSyncCalendars: () => void;
    /** 다운로드 폴더에 저장하고 파일 이름을 돌려줍니다 */
    onExport: () => Promise<string>;
    /** 검사만 합니다. 이상한 파일이면 던집니다 */
    onReadBackup: (file: File) => Promise<Backup>;
    onImport: (backup: Backup) => Promise<Merged['added']>;
    /** 이 영역이 쓸 수 있는 최대 높이. 넘치는 만큼은 끌어서 봅니다 */
    maxHeight: number;
    /** 배율. 끄는 거리를 화면 픽셀에서 CSS 픽셀로 되돌리는 데 씁니다 */
    zoomFactor?: number;
  } = $props();

  // 할 일이 남아 있으면 지울 수 없습니다. 되돌릴 방법이 없는 삭제는 막습니다.
  // tasks에는 살아 있는 할 일만 들어옵니다 — 완료한 것은 기록으로 옮겨 갔고,
  // 기록에는 주제 이름이 함께 있어서 주제를 지워도 읽을 수 있습니다.
  const openCount = $derived(
    new Map(categories.map((c) => [c.id, tasks.filter((t) => t.categoryId === c.id).length]))
  );

  /**
   * 설정이 길어지면 창이 끝없이 자라지 않도록 상한을 두고 끌어서 봅니다.
   *
   * 위젯은 이 영역 위에 그대로 남아 스크롤에서 빠져 있습니다. 그래서 어떤
   * 컨트롤을 쓰려고 끌어 내리든, 그 컨트롤이 보이는 순간 위젯도 같이 보입니다 —
   * 바꾼 결과를 못 보면서 조작하는 상황이 생기지 않습니다.
   */
  let content: HTMLElement | undefined = $state();
  let contentHeight = $state(0);
  let pan = $state(0);
  let dragging = $state(false);

  const range = $derived(Math.max(0, contentHeight - maxHeight));
  const offset = $derived(Math.min(pan, range));
  const boxHeight = $derived(Math.min(contentHeight || maxHeight, maxHeight));

  $effect(() => {
    if (!content) return;
    const el = content;
    const measure = () => (contentHeight = el.scrollHeight);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    return () => observer.disconnect();
  });

  /* ---------- 캘린더 ---------- */

  let calUrl = $state('');
  let calTopic = $state('');
  let calBusy = $state(false);
  let calWhy = $state('');
  let calNote = $state('');
  /** 주소는 비밀번호와 같습니다. 화면을 찍거나 공유할 때 남지 않게 가려 둡니다 */
  let urlShown = $state(false);

  const nameOf = (id: string) => categories.find((c) => c.id === id)?.name ?? '(삭제된 주제)';

  /**
   * 마지막으로 받아온 시각.
   *
   * '방금'이라고만 적으면 무엇에 대한 방금인지도, 실제로 언제인지도 알 수
   * 없습니다. 시각을 그대로 적습니다. 오늘이면 시:분이면 충분하고, 그보다
   * 오래됐다면 며칠 묵었는지가 중요하므로 날짜를 붙입니다.
   */
  const pad = (n: number) => String(n).padStart(2, '0');

  function syncedLabel(at: number | null): string {
    if (!at) return '동기화 안 됨';
    const d = new Date(at);
    const clock = `${pad(d.getHours())}:${pad(d.getMinutes())}`;
    const sameDay = new Date().toDateString() === d.toDateString();
    return sameDay ? clock : `${d.getMonth() + 1}/${d.getDate()} ${clock}`;
  }

  /**
   * 주제 고르기.
   *
   * 브라우저 기본 select는 이 앱의 다른 어떤 것과도 닮지 않았습니다. 대신
   * 목록을 제자리에서 펼칩니다 — 이 패널은 잘린 창(overflow:hidden) 안에 있어서,
   * 떠오르는 방식으로 만들면 목록 아래쪽이 잘립니다. QuickAdd의 팝오버가 창
   * 밖으로 나가 잘리던 것과 같은 문제입니다.
   */
  let topicOpen = $state(false);
  let newTopic = $state('');
  let addingTopic = $state(false);

  function pickTopic(id: string) {
    calTopic = id;
    topicOpen = false;
    addingTopic = false;
  }

  function confirmNewTopic() {
    const name = newTopic.trim();
    if (!name) return;
    const id = onAddTopic(name);
    calTopic = id;
    newTopic = '';
    addingTopic = false;
    topicOpen = false;
  }

  async function submitCalendar() {
    const url = calUrl.trim();
    const topic = calTopic;
    if (!url || !topic || calBusy) return;
    calBusy = true;
    calWhy = '';
    calNote = '';
    try {
      await onAddCalendar(url, topic);
      calUrl = '';
      urlShown = false;
    } catch (err) {
      calWhy = reasonOf(err);
    } finally {
      calBusy = false;
    }
  }

  /** 앱에서 끊어도 원본 캘린더는 여전히 열려 있습니다. 끊었다고 안심하지 않게 적습니다 */
  async function disconnect(cal: Subscription) {
    calWhy = '';
    calNote = '';
    try {
      if (!(await onRemoveCalendar(cal.id))) {
        calWhy =
          '연결은 해제했지만 이 PC에 저장된 주소나 일정을 다 지우지 못했습니다. 앱을 다시 켜면 한 번 더 지웁니다.';
      }
    } catch (err) {
      calWhy = `연결을 해제하지 못했습니다. ${reasonOf(err)}`;
      return;
    }
    calNote = cal.label.includes('iCloud')
      ? '연결을 해제했습니다. iCloud 캘린더는 아직 공개되어 있습니다. 공유를 끝내려면 iPhone에서 ‘공개 캘린더’를 끄세요.'
      : '연결을 해제했습니다. 원래 캘린더의 주소와 공개 설정은 그대로입니다.';
  }

  /* ---------- 백업 ---------- */

  let picker: HTMLInputElement | undefined = $state();
  /** 고른 파일. 무엇이 들었는지 보여 주고 한 번 더 눌러야 들어옵니다 */
  let picked = $state.raw<Backup | null>(null);
  let backupBusy = $state(false);
  let backupNote = $state('');
  let backupWhy = $state('');

  /** 결과는 사라지지 않습니다. 파일 이름은 찾으러 가는 동안 보고 있어야 합니다 */
  async function runBackup(work: () => Promise<string>) {
    if (backupBusy) return;
    backupBusy = true;
    backupNote = '';
    backupWhy = '';
    try {
      backupNote = await work();
    } catch (err) {
      backupWhy = reasonOf(err);
    } finally {
      backupBusy = false;
    }
  }

  const reconnect = (n: number) => `캘린더 ${n}개는 주소를 옮기지 않으니 다시 연결해 주세요.`;

  const doExport = () =>
    runBackup(async () => {
      picked = null;
      const name = await onExport();
      const base = `다운로드 폴더에 ${name}으로 저장했습니다.`;
      return calendars.length > 0
        ? `${base} 캘린더 주소는 비밀번호와 같아서 넣지 않았습니다.`
        : base;
    });

  const doPick = (input: HTMLInputElement) =>
    runBackup(async () => {
      const file = input.files?.[0];
      // 비워 두어야 같은 파일을 다시 골라도 알아챕니다.
      input.value = '';
      picked = null;
      if (file) picked = await onReadBackup(file);
      return '';
    });

  const doImport = (backup: Backup) =>
    runBackup(async () => {
      const added = await onImport(backup);
      picked = null;
      const base =
        added.tasks + added.categories + added.archive === 0
          ? '새로 추가할 항목이 없습니다.'
          : `할 일 ${added.tasks}개, 주제 ${added.categories}개, 완료 기록 ${added.archive}개를 추가했습니다.`;
      return backup.calendarCount > 0 ? `${base} ${reconnect(backup.calendarCount)}` : base;
    });

  function dayOf(at: number): string {
    const d = new Date(at);
    return `${d.getFullYear()}년 ${d.getMonth() + 1}월 ${d.getDate()}일`;
  }

  /* ---------- 시작 · 업데이트 ---------- */

  /** Microsoft Store로 설치한 앱. 업데이트는 스토어가 합니다 */
  let storeApp = $state(false);

  $effect(() => {
    void isStoreApp().then((yes) => (storeApp = yes));
  });

  let autostart = $state(false);
  const autostartLabel = isMac ? '로그인 시 자동 실행' : 'Windows 시작 시 자동 실행';
  /**
   * 스토어 버전에서 켜지 못한 사유.
   *
   * 사용자가 Windows에서 끈 자동 실행은 앱이 다시 켤 수 없습니다. 말없이
   * 되돌아가기만 하면 스위치가 고장 난 것으로 보이므로 어디서 켜는지 적습니다.
   */
  let autostartWhy = $state('');

  $effect(() => {
    void isAutostartOn().then((on) => (autostart = on));
  });

  async function toggleAutostart() {
    const next = !autostart;
    autostart = next; // 먼저 반응하고
    autostartWhy = '';
    try {
      await setAutostart(next);
    } catch (err) {
      // 실패하면 되돌립니다. 켜졌다고 표시해놓고 실제로는 안 켜지는 게
      // 가장 나쁜 결과입니다.
      autostart = !next;
      autostartWhy = storeApp ? reasonOf(err) : `자동 실행을 설정하지 못했습니다: ${reasonOf(err)}`;
    }
  }

  /* ---------- 단축키 ---------- */

  /** 브라우저 개발 중에는 null이고, 그때는 이 갈래를 그리지 않습니다 */
  let shortcut = $state.raw<ShortcutStatus | null>(null);
  let shortcutBusy = $state(false);
  let shortcutWhy = $state('');
  /** 새 조합을 기다리는 중. 누르고 있는 수식 키를 담습니다 */
  let recording = $state<string[] | null>(null);
  let recordNote = $state('');

  const UNHEARD = '지금 쓰는 조합이거나 다른 프로그램이 쓰는 조합일 수 있습니다. 다른 조합을 눌러 주세요.';

  $effect(() => {
    void shortcutStatus().then(
      (now) => (shortcut = now),
      (err) => (shortcutWhy = reasonOf(err))
    );
  });

  async function changeShortcut(enabled: boolean, keys: string) {
    if (shortcutBusy) return;
    shortcutBusy = true;
    shortcutWhy = '';
    recordNote = '';
    try {
      shortcut = await setShortcut(enabled, keys);
    } catch (err) {
      const kept = shortcut?.active ? ` 지금은 ${shortcut.keys}를 그대로 씁니다.` : '';
      shortcutWhy = reasonOf(err) + kept;
    } finally {
      shortcutBusy = false;
    }
  }

  function toggleRecording() {
    recording = recording ? null : [];
    recordNote = '';
    shortcutWhy = '';
  }

  function onRecordKey(e: KeyboardEvent) {
    if (!recording) return;
    // Tab으로 빠져나가는 길은 막지 않습니다.
    if (e.key === 'Tab' && !e.ctrlKey && !e.altKey) return;
    // 위젯의 Ctrl+Z나 배율 단축키가 함께 듣지 않게 합니다.
    e.preventDefault();
    e.stopPropagation();
    if (e.repeat) return;
    if (e.key === 'Escape' && heldKeys(e).length === 0) {
      recording = null;
      recordNote = '';
      return;
    }
    const read = readCombo(e);
    recording = heldKeys(e);
    recordNote = read.kind === 'bad' ? SHORTCUT_RULE : '';
    if (read.kind === 'combo') {
      recording = null;
      void changeShortcut(true, read.keys);
    }
  }

  /**
   * 다른 프로그램이 쥔 조합은 여기까지 오지 않습니다. Windows가 그쪽에만 주고
   * 우리에게는 수식 키만 옵니다. 아무 말이 없으면 고장으로 보입니다.
   */
  function onRecordRelease(e: KeyboardEvent) {
    if (!recording) return;
    e.preventDefault();
    e.stopPropagation();
    const held = heldKeys(e);
    if (held.length < recording.length && recording.length >= 2 && !recordNote) recordNote = UNHEARD;
    recording = held;
  }

  function onRecordBlur() {
    if (!recording) return;
    recordNote = recording.length >= 2 ? `바꾸지 않았습니다. ${UNHEARD}` : '';
    recording = null;
  }

  let newVersion = $state<string | null>(null);
  let updateBusy = $state(false);
  let updateNote = $state('');
  let progress = $state<number | null>(null);
  /**
   * 실패한 사유. 상태줄이 아니라 아래 한 줄을 통째로 씁니다.
   *
   * 이 앱은 남의 컴퓨터에서 돕니다. 실패를 '실패'라고만 적으면 무엇이
   * 잘못됐는지 알아낼 통로가 사라집니다 — 사용자가 화면에서 읽어 전해 주는
   * 것 말고는 방법이 없는데, 화면에 아무 말도 없으니까요.
   *
   * 그래서 사라지지 않습니다. 다음에 다시 누를 때까지 남습니다. 캘린더
   * 오류를 적는 방식과 같습니다.
   */
  let updateWhy = $state('');

  /**
   * ' 업데이트'라는 이름은 그대로 두고 상태만 옆에 씁니다.
   *
   * 이름 자리를 상태가 갈아치우면 무엇에 대한 줄인지가 순간순간 사라져서,
   * 눈이 매번 다시 읽어야 합니다. 이름은 고정된 이정표여야 합니다.
   */
  const updateStatus = $derived.by(() => {
    if (updateNote) return updateNote;
    if (progress !== null) return `다운로드 중… ${progress}%`;
    if (updateBusy) return '확인 중…';
    if (newVersion) return `새 버전 v${newVersion}`;
    return '';
  });

  $effect(() => {
    let stop: (() => void) | undefined;
    void onUpdateProgress((pct) => (progress = pct)).then((fn) => (stop = fn));
    return () => stop?.();
  });

  /**
   * 눌렀는데 아무 표시도 없으면 사용자는 고장과 구분할 수 없습니다.
   * '최신 버전입니다'도 답이므로 반드시 적고, 잠시 뒤 원래 이름으로 돌립니다 —
   * 그대로 두면 다음에 눌러야 할 버튼인지 알 수 없습니다.
   */
  function note(text: string) {
    updateNote = text;
    setTimeout(() => (updateNote = ''), 4000);
  }

  async function onUpdateClick() {
    if (updateBusy) return;
    updateBusy = true;
    updateNote = '';
    updateWhy = '';
    try {
      if (newVersion) {
        await installUpdate(); // 성공하면 앱이 재시작하므로 여기로 돌아오지 않습니다
      } else {
        const found = await checkUpdate();
        newVersion = found;
        if (!found) note('최신 버전입니다');
      }
    } catch (err) {
      const reason = reasonOf(err);
      if (reason.includes('최신')) note('최신 버전입니다');
      else updateWhy = explainUpdateError(reason);
    } finally {
      updateBusy = false;
      progress = null;
    }
  }

  /** 4px은 움직여야 끄는 것으로 봅니다. 누르는 손이 흔들렸다고 화면이 밀리면 안 됩니다 */
  const DRAG_THRESHOLD = 4;

  function startPan(e: PointerEvent) {
    if (e.button !== 0 || range <= 0) return;
    const startY = e.clientY;
    const from = offset;
    let moved = false;

    const onMove = (ev: PointerEvent) => {
      const delta = (ev.clientY - startY) / (zoomFactor || 1);
      if (!moved && Math.abs(delta) < DRAG_THRESHOLD) return;
      moved = true;
      dragging = true;
      pan = Math.max(0, Math.min(range, from - delta));
    };

    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      dragging = false;
      // 정말 끌었다면 손을 뗀 자리의 버튼이 눌리면 안 됩니다
      if (moved) {
        window.addEventListener('click', (ev) => ev.stopPropagation(), {
          capture: true,
          once: true,
        });
      }
    };

    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  }

  function wheelPan(e: WheelEvent) {
    if (e.ctrlKey || e.metaKey || range <= 0) return; // 배율 조작은 가로채지 않습니다
    e.preventDefault();
    pan = Math.max(0, Math.min(range, offset + e.deltaY));
  }
</script>

<section
  class="editor"
  style:--surface={theme.surface.background}
  style:--surface-border={theme.surface.border}
  style:--text={theme.surface.text}
  style:--text-muted={theme.surface.textMuted}
  style:--deadline={theme.surface.deadline}
  style:--fs-meta="{theme.type.meta}px"
  style:--fs-name="{theme.type.category}px"
>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="viewport"
    class:pannable={range > 0}
    class:dragging
    style:height="{boxHeight}px"
    onpointerdown={startPan}
    onwheel={wheelPan}
  >
    <div class="content" bind:this={content} style:transform="translateY({-offset}px)">
      <h2>주제 편집</h2>

      <ul>
        {#each categories as category, i (category.id)}
          {@const open = openCount.get(category.id) ?? 0}
          {@const linked = calendars.some((c) => c.categoryId === category.id)}
          <li>
            <input
              class="rename"
              value={category.name}
              aria-label="주제 이름"
              oninput={(e) => onRename(category.id, e.currentTarget.value)}
            />

            <button
              class="nudge"
              disabled={i === 0}
              aria-label="위로"
              onclick={() => onMove(category.id, -1)}>↑</button
            >
            <button
              class="nudge"
              disabled={i === categories.length - 1}
              aria-label="아래로"
              onclick={() => onMove(category.id, 1)}>↓</button
            >
            <button
              class="danger"
              disabled={open > 0 || linked || categories.length <= 1}
              title={open > 0
                ? `할 일 ${open}개가 남아 있어 삭제할 수 없습니다`
                : linked
                  ? '연결된 캘린더가 있어 삭제할 수 없습니다'
                : categories.length <= 1
                  ? '마지막 주제는 삭제할 수 없습니다'
                  : '주제 삭제'}
              aria-label="{category.name} 삭제"
              onclick={() => onRemove(category.id)}>삭제</button
            >
          </li>
        {/each}
      </ul>

      <button class="add" onclick={onAdd}>＋ 주제 추가</button>

      <!--
        보기 — 화면에 얼마나 담을지. 배율과 주제 수는 사실 같은 질문에 대한 답이라
        나란히 둡니다. 둘 다 결과가 그 자리에서 즉시 보이므로 위젯 안에 있어야 합니다.
      -->
      <h2 class="section">보기</h2>

      <div class="row">
        <span class="label">배율</span>
        <button class="nudge" aria-label="축소" disabled={zoom <= zoomSteps[0]} onclick={() => onZoom(-1)}
          >−</button
        >
        <span class="count">{Math.round(zoom * 100)}%</span>
        <button
          class="nudge"
          aria-label="확대"
          disabled={zoom >= zoomSteps[zoomSteps.length - 1]}
          onclick={() => onZoom(1)}>＋</button
        >
      </div>

      <h2 class="section">캘린더 연동</h2>

      <!--
        어디서 주소를 가져오는지 적어 둡니다. 이 화면만 보고는 무엇을 붙여넣어야
        할지 알 방법이 없고, 구글과 애플은 부르는 이름조차 다릅니다.

        하나씩만 펼칩니다. 자기 것이 아닌 순서까지 늘어놓으면 따라 할 줄을 찾기
        어렵습니다. 주의할 점은 하기 전에 읽어야 하므로 순서보다 위에 둡니다.
      -->
      <div class="guide">
        <p>
          구독 주소(ICS)를 연결하면 일정을 함께 보여 줍니다. 읽기만 하므로 수정은 원래 캘린더에서
          합니다.
        </p>
      </div>

      <div class="guides">
        <details name="calendar-guide">
          <summary>구글 캘린더 주소 찾기</summary>
          <p class="warn">
            이 주소를 아는 사람은 누구나 일정을 볼 수 있습니다. <em>다른 사람에게 알려 주지 마세요.</em>
          </p>
          <ol>
            <li>PC 웹 브라우저에서 구글 캘린더를 열고 <em>설정</em>으로 들어갑니다.</li>
            <li>왼쪽 <em>내 캘린더의 설정</em>에서 연결할 캘린더를 선택합니다.</li>
            <li><em>캘린더 통합</em>을 누릅니다.</li>
            <li><em>iCal 형식의 비공개 주소</em>를 복사합니다.</li>
          </ol>
          <p>
            학교나 회사 계정은 관리자가 공유를 막아 이 주소가 없을 수 있습니다. 주소가 알려졌다면
            같은 화면에서 <em>재설정</em>하고 새 주소로 다시 연결하세요.
          </p>
        </details>

        <details name="calendar-guide">
          <summary>iCloud(애플) 캘린더 주소 찾기</summary>
          <p class="warn">
            공개 캘린더로 바꾸면 <em>링크를 가진 누구나 이 캘린더의 일정을 읽을 수 있습니다.</em>
            민감한 일정은 먼저 다른 캘린더로 옮겨 두세요.
          </p>
          <ol>
            <li>iPhone의 캘린더 앱에서 캘린더 목록을 엽니다.</li>
            <li>연결할 캘린더 옆의 <em>ⓘ</em>를 누릅니다.</li>
            <li><em>공개 캘린더</em>를 켭니다.</li>
            <li><em>링크 공유</em>를 눌러 주소를 복사하고, 이 PC로 옮깁니다.</li>
          </ol>
          <p>
            GravityDue에서 연결을 해제해도 <em>공개 설정은 그대로 남습니다.</em> 공유를 끝내려면
            iPhone에서 공개 캘린더를 끄세요.
          </p>
        </details>

        <details name="calendar-guide">
          <summary>다른 캘린더의 ICS 주소</summary>
          <p class="warn">
            주소를 아는 사람은 누구나 일정을 볼 수 있습니다. <em>다른 사람에게 알려 주지 마세요.</em>
          </p>
          <ol>
            <li>쓰는 캘린더의 설정에서 ICS 또는 iCal 구독 주소를 찾습니다.</li>
            <li><em>https://</em>나 <em>webcal://</em>로 시작하는 주소를 복사합니다.</li>
          </ol>
          <p>캘린더를 보는 웹페이지 주소나 내려받은 .ics 파일은 연결할 수 없습니다.</p>
        </details>
      </div>

      {#each calendars as cal (cal.id)}
        <div class="row sub">
          <span class="label">{nameOf(cal.categoryId)} · {cal.label || '캘린더'}</span>
          <span class="status" class:stale={!!cal.error}>{syncedLabel(cal.syncedAt)}</span>
          <button class="danger" aria-label="연결 해제" onclick={() => disconnect(cal)}>
            연결 해제
          </button>
        </div>
        {#if cal.error}
          <div class="row why"><span>{cal.error}</span></div>
        {/if}
      {/each}

      {#if calNote}<div class="guide" role="status"><p>{calNote}</p></div>{/if}

      <div class="guide">
        <p>복사한 주소를 붙여넣고, 일정을 놓을 주제를 고른 뒤 연결을 누르세요.</p>
      </div>

      <div class="row">
        <input
          class="rename"
          type={urlShown ? 'text' : 'password'}
          placeholder="캘린더 주소 붙여넣기"
          aria-label="캘린더 주소"
          autocomplete="off"
          spellcheck="false"
          value={calUrl}
          oninput={(e) => {
            calUrl = e.currentTarget.value;
            calWhy = '';
          }}
          onkeydown={(e) => {
            if (e.key === 'Enter') void submitCalendar();
          }}
        />
        {#if calUrl}
          <button class="nudge action" aria-pressed={urlShown} onclick={() => (urlShown = !urlShown)}>
            {urlShown ? '가리기' : '보기'}
          </button>
        {/if}
      </div>

      <!--
        주제 고르기. 제자리에서 펼칩니다 — 떠오르면 잘린 창 밖으로 나갑니다.

        고르기 전에는 등록을 막습니다. 버튼이 '주제 선택'이라고 해놓고 몰래
        첫 주제에 넣으면, 나중에 엉뚱한 레인에서 일정을 찾게 됩니다.
      -->
      <!--
        주제 고르기와 등록을 한 줄에 둡니다. 등록은 글자만큼만 차지하고 나머지를
        주제가 채웁니다 — 고르는 일이 넓고 마무리가 좁은 것이 순서와 맞습니다.
        목록은 주제 버튼 아래에 그 폭 그대로 붙어야 무엇의 목록인지 보입니다.
      -->
      <div class="row top">
        <div class="picker">
          <button class="nudge topic" onclick={() => (topicOpen = !topicOpen)}>
            <span>{calTopic ? nameOf(calTopic) : '주제 선택'}</span>
            <span class="caret" class:up={topicOpen}>▾</span>
          </button>

          {#if topicOpen}
            <div class="options">
              {#each categories as c (c.id)}
                <button class="option" class:on={c.id === calTopic} onclick={() => pickTopic(c.id)}>
                  {c.name}
                </button>
              {/each}

              {#if addingTopic}
                <div class="row">
                  <!-- svelte-ignore a11y_autofocus -->
                  <input
                    class="rename"
                    placeholder="새 주제 이름"
                    autofocus
                    bind:value={newTopic}
                    onkeydown={(e) => {
                      if (e.key === 'Enter') confirmNewTopic();
                      if (e.key === 'Escape') addingTopic = false;
                    }}
                  />
                  <button class="nudge" disabled={!newTopic.trim()} onclick={confirmNewTopic}>
                    확인
                  </button>
                </div>
              {:else}
                <button class="option new" onclick={() => (addingTopic = true)}>＋ 주제 추가</button>
              {/if}
            </div>
          {/if}
        </div>

        <button
          class="add register"
          disabled={!calUrl.trim() || !calTopic || calBusy}
          onclick={() => void submitCalendar()}
        >
          {calBusy ? '연결 중…' : '연결'}
        </button>
      </div>
      {#if calWhy}<div class="row why" role="alert"><span>{calWhy}</span></div>{/if}

      {#if calendars.length > 0}
        <div class="row">
          <span class="label">20분마다 자동 동기화</span>
          <button class="danger action" onclick={onSyncCalendars}>지금 동기화</button>
        </div>
      {/if}

      <h2 class="section">알림</h2>

      <!--
        켜야 아래 항목이 나타납니다. 꺼진 채로 하위 항목을 흐리게 남겨 두면
        만질 수 있는 것처럼 보이는데 실제로는 아무 효과가 없어서, 아예 감추는
        편이 정직합니다.
      -->
      <div class="row">
        <span class="label">마감 알림</span>
        <button
          class="toggle"
          class:on={settings.notify}
          role="switch"
          aria-label="마감 알림"
          aria-checked={settings.notify}
          onclick={() => onSettings({ notify: !settings.notify })}
        >
          <span class="knob"></span>
        </button>
      </div>

      {#if settings.notify}
        {#each [
          { key: 'notifyDayBefore' as const, label: '마감 24시간 전' },
          { key: 'notifyHourBefore' as const, label: '마감 1시간 전' },
          { key: 'nightAlerts' as const, label: '야간 알림 받기' },
        ] as item (item.key)}
          <div class="row sub">
            <span class="label">{item.label}</span>
            <button
              class="toggle"
              class:on={settings[item.key]}
              role="switch"
              aria-label={item.label}
              aria-checked={settings[item.key]}
              onclick={() => onSettings({ [item.key]: !settings[item.key] })}
            >
              <span class="knob"></span>
            </button>
          </div>
        {/each}
      {/if}

      {#if shortcut}
        <h2 class="section">단축키</h2>

        <div class="row">
          <span class="label">단축키로 위젯 불러오기</span>
          <button
            class="toggle"
            class:on={shortcut.enabled}
            role="switch"
            aria-label="단축키로 위젯 불러오기"
            aria-checked={shortcut.enabled}
            disabled={shortcutBusy}
            onclick={() => shortcut && changeShortcut(!shortcut.enabled, shortcut.keys)}
          >
            <span class="knob"></span>
          </button>
        </div>

        {#if shortcut.enabled}
          <!--
            조합을 그대로 버튼으로 둡니다. 누르면 그 자리에서 새 조합을 듣습니다.
            듣는 동안 다른 곳을 누르면 그만둡니다.
          -->
          <div class="row sub">
            <span class="label">단축키</span>
            {#if shortcut.keys !== shortcut.defaultKeys && !recording}
              <button
                class="nudge action"
                disabled={shortcutBusy}
                onclick={() => shortcut && changeShortcut(true, shortcut.defaultKeys)}
              >
                기본값 복원
              </button>
            {/if}
            <button
              class="nudge keys"
              class:recording
              class:dead={!shortcut.active && !recording}
              disabled={shortcutBusy}
              aria-label={recording ? '새 단축키를 누르세요' : `단축키 ${shortcut.keys}, 눌러서 변경`}
              onclick={toggleRecording}
              onkeydown={onRecordKey}
              onkeyup={onRecordRelease}
              onblur={onRecordBlur}
            >
              {#if recording}
                {recording.length > 0 ? `${recording.join('+')}+…` : '새 조합을 누르세요'}
              {:else}
                {shortcut.keys}
              {/if}
            </button>
          </div>
          {#if recordNote || recording}
            <div class="guide indent" role="status">
              <p>{recordNote || `${SHORTCUT_RULE} 그만두려면 Esc를 누르세요.`}</p>
            </div>
          {/if}
          {#if shortcut.problem && !recording && !shortcutWhy}
            <div class="row why" role="alert">
              <span>{shortcut.problem}</span>
              <button
                class="nudge action"
                disabled={shortcutBusy}
                onclick={() => shortcut && changeShortcut(true, shortcut.keys)}>다시 시도</button
              >
            </div>
          {/if}
        {/if}
        {#if shortcutWhy}<div class="row why" role="alert"><span>{shortcutWhy}</span></div>{/if}

        <div class="guide">
          <p>
            단축키가 없어도 {isMac ? '메뉴 막대' : 'Windows 알림 영역'}의 GravityDue 아이콘에서
            <em>위젯 표시</em>를 선택하면 위젯이 앞으로 나옵니다.
          </p>
        </div>
      {/if}

      <h2 class="section">백업</h2>

      <div class="row">
        <span class="label">할 일 내보내기</span>
        <button class="nudge action" disabled={backupBusy} onclick={doExport}>저장</button>
      </div>
      <div class="row">
        <span class="label">할 일 가져오기</span>
        <button class="nudge action" disabled={backupBusy} onclick={() => picker?.click()}>
          파일 선택
        </button>
        <input
          bind:this={picker}
          type="file"
          accept=".json,application/json"
          hidden
          onchange={(e) => doPick(e.currentTarget)}
        />
      </div>
      {#if picked}
        {@const file = picked}
        <div class="guide">
          <p>
            <em>{dayOf(file.exportedAt)}에 내보낸 파일</em> · 할 일 {file.tasks.length}개, 주제
            {file.categories.length}개, 완료 기록 {file.archive.length}개
          </p>
          <p>지금 있는 할 일은 그대로 두고, 파일에만 있는 항목을 추가합니다.</p>
        </div>
        <div class="row end">
          <button class="nudge action" disabled={backupBusy} onclick={() => (picked = null)}>
            취소
          </button>
          <button class="nudge action" disabled={backupBusy} onclick={() => doImport(file)}>
            가져오기
          </button>
        </div>
      {/if}
      {#if backupNote}<div class="guide" role="status"><p>{backupNote}</p></div>{/if}
      {#if backupWhy}<div class="row why" role="alert"><span>{backupWhy}</span></div>{/if}

      <h2 class="section">일반</h2>

      <div class="row">
        <span class="label">{autostartLabel}</span>
        <button
          class="toggle"
          class:on={autostart}
          role="switch"
          aria-checked={autostart}
          aria-label={autostartLabel}
          onclick={toggleAutostart}
        >
          <span class="knob"></span>
        </button>
      </div>
      {#if autostartWhy}<div class="row why"><span>{autostartWhy}</span></div>{/if}

      <!--
        눌렀는데 아무 표시도 없으면 사용자는 고장과 구분할 수 없습니다.
        '최신 버전입니다'도 답이므로 반드시 적습니다.
      -->
      <!--
        버전을 보여 줍니다.
        스스로 업데이트하는 앱이 자기 버전을 말하지 않으면, 남의 컴퓨터에서
        무엇이 돌고 있는지 확인할 방법이 없습니다. 고장 신고를 받았을 때
        가장 먼저 필요한 값입니다.
      -->
      <div class="row">
        <span class="label">버전</span>
        <span class="status">{__APP_VERSION__}</span>
      </div>

      <div class="row">
        <span class="label">업데이트</span>
        {#if storeApp}
          <span class="status">Microsoft Store에서 자동으로 업데이트됩니다</span>
        {:else}
          {#if updateStatus}<span class="status" class:ready={newVersion}>{updateStatus}</span>{/if}
          <button class="danger action" disabled={updateBusy} onclick={onUpdateClick}>
            {newVersion ? '업데이트' : '업데이트 확인'}
          </button>
        {/if}
      </div>
      {#if updateWhy}<div class="row why"><span>{updateWhy}</span></div>{/if}
    </div>

    <!-- 스크롤바를 두지 않기로 했으므로 "더 있다"는 이 그늘로만 전해집니다 -->
    {#if offset > 0.5}<div class="fade up"></div>{/if}
    {#if offset < range - 0.5}<div class="fade down"></div>{/if}
  </div>
</section>

<style>
  /**
   * 폭은 위젯이 정합니다. 설정은 거기 맞춰 늘어날 뿐입니다.
   *
   * 패널이 inline-flex라 가장 넓은 자식을 따라갑니다. 그런데 안내문 한 줄의
   * max-content가 561px이라, 그냥 두면 설정 카드가 위젯보다 24px 넓어져 두
   * 카드의 세로선이 어긋납니다.
   *
   * width:0으로 폭 계산에서 빠지고 min-width:100%로 정해진 폭에 맞춥니다.
   * 배율 150%에서만 우연히 맞아 보였는데, 그건 창이 좁아 눌린 것이지 맞은
   * 것이 아니었습니다.
   */
  .editor {
    width: 0;
    min-width: 100%;
    border-radius: 14px;
    padding: 12px 9px 14px;
    background: var(--surface);
    border: 1px solid var(--surface-border);
    color: var(--text);
  }

  /**
   * 상한 있는 창. 내용이 넘치면 끌어서 봅니다.
   *
   * 좌우 5px은 초점 테두리의 자리입니다. 테두리는 요소 바깥으로 4px(굵기
   * 2px + 간격 2px) 나가는데, 여백이 없으면 폭을 꽉 채운 입력칸을 클릭했을
   * 때 정확히 그 4px이 잘립니다. 주제 이름 칸도 캘린더 주소 칸도 왼쪽이
   * 잘려 보였던 이유입니다.
   *
   * overflow:hidden은 테두리 상자가 아니라 패딩 상자에서 자릅니다. 그래서
   * 패딩만 주면 안쪽 내용은 그대로 잘리고 테두리만 살아남습니다.
   *
   * 대신 .editor의 좌우 여백을 5px 줄였습니다. 줄들이 놓이는 자리는 이전과
   * 같습니다 — 자리를 옮긴 것이 아니라 잘릴 여지를 없앤 것입니다.
   */
  .viewport {
    position: relative;
    overflow: hidden;
    padding-inline: 5px;
  }

  .viewport.pannable {
    cursor: grab;
    touch-action: none;
  }

  .viewport.dragging {
    cursor: grabbing;
  }

  .content {
    display: flex;
    flex-direction: column;
    gap: 9px;
  }

  .fade {
    position: absolute;
    left: 0;
    right: 0;
    height: 14px;
    pointer-events: none;
  }

  .fade.up {
    top: 0;
    background: linear-gradient(to bottom, rgba(10, 11, 16, 0.8), transparent);
  }

  .fade.down {
    bottom: 0;
    background: linear-gradient(to top, rgba(10, 11, 16, 0.8), transparent);
  }

  /**
   * 소제목은 본문과 같은 글꼴을 씁니다.
   *
   * 고정폭에 자간을 넓히고 색까지 흐리게 하면 네 가지가 한꺼번에 약해지는
   * 방향이라 위계가 서지 않습니다. 고정폭은 이 앱에서 '시간 축'이라는 뜻을
   * 지고 있으니(12h, DUE) 소제목이 빌려 쓸 채널도 아닙니다.
   * 크기와 굵기로만 구분하고, 갈래는 얇은 선이 나눕니다.
   */
  h2 {
    font: inherit;
    font-size: var(--fs-name);
    font-weight: 700;
    color: var(--text);
    margin: 0;
  }

  .guide p,
  details,
  .why span {
    word-break: keep-all;
    overflow-wrap: anywhere;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 7px;
  }

  ul li {
    display: flex;
    align-items: center;
    gap: 7px;
  }

  .row {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .row.end {
    justify-content: flex-end;
  }

  /* 큰 갈래를 나눕니다. 주제 편집과 환경설정은 성격이 다른 일입니다 */
  .section {
    padding-top: 9px;
    border-top: 1px solid rgba(255, 255, 255, 0.09);
  }

  /**
   * 온오프 스위치.
   *
   * 체크박스 대신 쓰는 이유는 오른쪽 끝에 정렬되기 때문입니다. 라벨은 왼쪽,
   * 상태는 오른쪽 — 위의 배율·주제 수 행과 같은 축에 서서 눈이 한 줄로 훑힙니다.
   */
  .toggle {
    flex: none;
    width: 42px;
    height: 24px;
    padding: 0;
    border-radius: 12px;
    border: 1px solid rgba(255, 255, 255, 0.2);
    background: rgba(255, 255, 255, 0.08);
    cursor: pointer;
    position: relative;
    transition: background 0.15s ease, border-color 0.15s ease;
  }

  .toggle:hover {
    border-color: rgba(255, 255, 255, 0.4);
  }

  /* 켜짐이 확실히 켜져 보여야 합니다. 예전 색은 어두운 표면 위에서 꺼짐과
     잘 구분되지 않아, 켜져 있는데도 꺼진 것으로 읽혔습니다. */
  .toggle.on {
    background: #6a5fd0;
    border-color: rgba(190, 182, 255, 0.85);
  }

  .knob {
    position: absolute;
    top: 3px;
    left: 3px;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: rgba(255, 255, 255, 0.75);
    transition: transform 0.15s ease, background 0.15s ease;
  }

  .toggle.on .knob {
    transform: translateX(18px);
    background: #fff;
  }

  @media (prefers-reduced-motion: reduce) {
    .toggle,
    .knob {
      transition: none;
    }
  }

  /* 상태는 이름보다 밝게 둡니다. 둘 다 흐리면 지금 무슨 일이 벌어지는지
     눈에 안 들어옵니다. 퍼센트가 흔들리지 않게 고정폭 숫자를 씁니다. */
  .status {
    font-size: var(--fs-meta);
    color: var(--text);
    font-variant-numeric: tabular-nums;
    white-space: nowrap;
  }

  /* 사유는 한 줄 통째로 씁니다. 줄여 봤자 무엇을 고칠지 알 수 없게 됩니다 */
  .why {
    padding-left: 12px;
  }

  .why span {
    flex: 1;
    font-size: var(--fs-meta);
    color: var(--deadline);
    line-height: 1.35;
  }

  .status.stale {
    color: var(--deadline);
  }

  /**
   * 안내문. 서비스 이름과 경로를 줄로 나눕니다.
   *
   * 한 줄에 붙여 쓰면 '구글'이 경로의 첫 단어처럼 읽혀서, 어디까지가 이름이고
   * 어디부터가 따라 할 순서인지 눈으로 갈리지 않습니다.
   */
  .guide {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .guide p {
    margin: 0;
    font-size: var(--fs-meta);
    line-height: 1.5;
    color: var(--text-muted);
  }

  .guide.indent {
    padding-left: 12px;
  }

  .guide em,
  details em {
    font-style: normal;
    color: var(--text);
  }

  /* 서비스별 순서. 이름 줄만 보이다가 누르면 그 자리에서 펼쳐집니다 */
  .guides {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  details {
    border-radius: 7px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.1);
    font-size: var(--fs-meta);
    line-height: 1.5;
    color: var(--text-muted);
  }

  summary {
    display: flex;
    align-items: center;
    justify-content: space-between;
    min-height: 26px;
    padding: 3px 9px;
    border-radius: 7px;
    color: var(--text);
    cursor: pointer;
    list-style: none;
  }

  summary::after {
    content: '▾';
    font-size: 9px;
    opacity: 0.6;
  }

  details[open] > summary::after {
    transform: rotate(180deg);
  }

  summary:hover {
    background: rgba(255, 255, 255, 0.08);
  }

  details p,
  details ol {
    margin: 0;
    padding-inline: 10px;
  }

  details ol {
    padding: 6px 10px 6px 27px;
  }

  details > :last-child {
    padding-bottom: 8px;
  }

  details .warn {
    padding-top: 4px;
  }

  /* 켜 두었지만 지금은 듣지 못하는 조합 */
  .keys.dead {
    color: var(--text-muted);
    text-decoration: line-through;
  }

  .keys.recording {
    background: rgba(90, 80, 190, 0.32);
    border-color: rgba(190, 182, 255, 0.85);
  }

  /* 주제 고르기 — 앱의 다른 버튼과 같은 모양을 씁니다 */
  /**
   * 주소 칸과 같은 폭으로 한 줄을 채웁니다.
   *
   * 옆에 등록 버튼을 나란히 두면 둘이 같은 층위로 보여서, 주제를 고르는 일과
   * 등록하는 일이 동시에 할 수 있는 것처럼 읽힙니다. 실제로는 주소를 넣고
   * 주제를 고른 뒤에야 등록입니다. 한 줄씩 내려가야 그 순서가 보입니다.
   */
  /* 목록이 딸려 있으므로 세로로 쌓입니다. 등록은 위쪽에 붙어 있어야 합니다 */
  .row.top {
    align-items: flex-start;
  }

  .picker {
    display: flex;
    flex-direction: column;
    gap: 4px;
    flex: 1;
    min-width: 0;
  }

  .row .topic {
    display: flex;
    align-items: center;
    justify-content: space-between;
    width: 100%;
    min-width: 0;
    padding: 6px 10px;
    font-weight: 600;
  }

  /* 등록은 글자만큼만. 고르는 일이 넓고 마무리가 좁은 것이 순서와 맞습니다 */
  .row .register {
    flex: none;
  }

  /* 나란히 선 둘은 키가 같아야 한 줄로 보입니다 — 26px과 30px이 붙어 있었습니다 */
  .row.top .topic {
    min-height: 30px;
  }

  .caret {
    font-size: 9px;
    opacity: 0.6;
    transition: transform 0.15s ease;
  }

  .caret.up {
    transform: rotate(180deg);
  }

  /* 제자리에서 펼칩니다. 떠오르면 잘린 창 밖으로 나가 아래쪽이 안 보입니다 */
  .options {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 6px;
    border-radius: 9px;
    background: rgba(255, 255, 255, 0.05);
    border: 1px solid rgba(255, 255, 255, 0.1);
  }

  .option {
    font: inherit;
    font-size: var(--fs-meta);
    text-align: left;
    color: var(--text);
    background: transparent;
    border: none;
    border-radius: 7px;
    padding: 7px 9px;
    min-height: 26px;
    cursor: pointer;
  }

  .option:hover {
    background: rgba(255, 255, 255, 0.12);
  }

  .option.on {
    background: rgba(90, 80, 190, 0.32);
    font-weight: 600;
  }

  .option.new {
    color: var(--text-muted);
  }

  .status.ready {
    color: #cfcbff;
    font-weight: 600;
  }

  /* 확인/설치 버튼. 삭제 버튼과 같은 모양이되 위험한 동작이 아닙니다 */
  .action {
    min-width: 46px;
  }

  /* 하위 항목은 한 단 들여씁니다 — 무엇에 딸린 설정인지 줄만 봐도 읽힙니다 */
  .row.sub .label {
    padding-left: 12px;
    color: var(--text-muted);
  }

  .label {
    flex: 1;
    font-size: var(--fs-meta);
    color: var(--text-muted);
  }

  .count {
    font-family: 'Cascadia Code', Consolas, ui-monospace, monospace;
    font-size: var(--fs-meta);
    font-variant-numeric: tabular-nums;
    color: var(--text);
    min-width: 28px;
    text-align: center;
  }


  .rename {
    flex: 1;
    min-width: 0;
    font: inherit;
    font-size: var(--fs-name);
    font-weight: 650;
    color: var(--text);
    background: rgba(255, 255, 255, 0.07);
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: 7px;
    padding: 4px 8px;
  }

  /**
   * 클릭 과녁은 최소 26px입니다.
   *
   * ↑↓와 −＋가 21×19였는데, 데스크톱에서 24×24가 실질 하한입니다. 그보다 작으면
   * 겨눴다고 생각한 곳과 실제로 눌리는 곳이 어긋나서, 눌렀는데 아무 일도 안
   * 일어나는 일이 생깁니다. 글자는 그대로 두고 과녁만 키웁니다.
   */
  .nudge,
  .danger,
  .add {
    font: inherit;
    font-size: var(--fs-meta);
    color: var(--text);
    background: rgba(255, 255, 255, 0.07);
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: 7px;
    cursor: pointer;
    flex: none;
    min-height: 26px;
    padding: 4px 8px;
  }

  .nudge {
    min-width: 26px;
  }

  .add {
    min-height: 30px;
  }

  .nudge {
    padding: 2px 7px;
    line-height: 1.2;
  }

  .add {
    align-self: flex-start;
    padding: 5px 11px;
  }

  .nudge:disabled,
  .danger:disabled {
    opacity: 0.32;
    cursor: default;
  }

  .danger:not(:disabled):hover {
    background: rgba(224, 86, 111, 0.28);
    border-color: rgba(224, 86, 111, 0.5);
  }

  .nudge:not(:disabled):not(.recording):hover,
  .add:hover {
    background: rgba(255, 255, 255, 0.16);
  }

  /* 가리기는 옆의 버튼이 합니다. Edge가 칸 안에 하나 더 그리는 것을 뺍니다 */
  input::-ms-reveal {
    display: none;
  }

  :global(button:focus-visible),
  summary:focus-visible,
  input:focus-visible {
    outline: 2px solid rgba(255, 255, 255, 0.7);
    outline-offset: 2px;
  }
</style>
