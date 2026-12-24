import { archiveTask, dropArchived, findArchived, pruneArchive, toTask } from './archive';
import { forgetTask } from './notify';
import { logError, logInfo, logWarn, reasonOf } from './log';
import { clearDone, loadOverlay, markDone, occurrenceOf, overlayKey } from './overlay';
import {
  CALENDAR_CACHE_FILE,
  migrateFromLocalStorage,
  readJson,
  readJsonStrict,
  removeJson,
  removeJsonStrict,
  writeJson,
} from './persist';
import { archiveIdOf, rollRepeat } from './repeat';
import { calendarLinks, explainFailure } from './calendarLink';
import { serial } from './serial';
import { theme } from './theme';
import { IcsSource, type Occurrence } from './sources/IcsSource';
import { LocalSource } from './sources/LocalSource';
import {
  AHEAD_DAYS,
  BACK_DAYS,
  connectedIds,
  labelFor,
  loadSubscriptions,
  saveSubscriptions,
  newSubscriptionId,
  type Subscription,
} from './subscriptions';
import type { Category, NewTask, Task, TaskSource } from './types';

export const CAT_KEY = 'reminder-widget:categories:v1';
export const TASK_KEY = 'reminder-widget:tasks:v1';
const SEED_KEY = 'reminder-widget:seeded';
const ZOOM_KEY = 'reminder-widget:zoom:v1';
const PER_PAGE_KEY = 'reminder-widget:perPage:v1';
const WIDE_LANES_KEY = 'reminder-widget:wideLanes:v1';
const PANEL_HEIGHT_KEY = 'reminder-widget:panelHeight:v1';

/**
 * 저장된 주제가 아직 없을 때 쓰는 목록.
 *
 * id는 고정입니다. 난수로 바꾸면 새로 켤 때마다 다른 id가 나와서, 파일을
 * 읽기 전에 만들어진 할 일이 매번 없는 주제를 가리키게 됩니다. 한 번만
 * 만들어 저장하는 길도 있지만 그건 '첫 실행'이라는 상태를 하나 더 만드는
 * 일이고, 이미 이 id를 들고 있는 사용자들의 데이터도 옮겨야 합니다.
 *
 * 고정 id 자체는 문제가 아니었습니다. 문제는 이 id를 다른 곳에서 글자로
 * 베껴 적고 그것을 진실로 믿은 쪽이었습니다. 그래서 베낀 자리를 없앴고,
 * 여기만 남습니다.
 */
export const SEED: Category[] = [
  { id: 'study', name: '업무', order: 0 },
  { id: 'life', name: '생활', order: 1 },
];

const local = new LocalSource();
export const source: TaskSource = local;

/** 항목의 소스에 따라 로컬 완료 기록과 구독 일정의 완료 표시를 처리합니다. */
const sources = new Map<string, TaskSource>([[source.id, source]]);

export function registerSource(next: TaskSource): void {
  sources.set(next.id, next);
}

const sourceOf = (task: Task): TaskSource => sources.get(task.sourceId ?? source.id) ?? source;

/**
 * 구독한 캘린더들.
 *
 * 화면에 보여줄 상태(마지막 동기화 시각, 실패 사유)라서 반응형으로 둡니다.
 */
export const calendars = $state({ list: [] as Subscription[] });

const icsSources = new Map<string, IcsSource>();

/** 20분마다 받아 옵니다. 마감이 시간~일 단위인 도구라 이 지연은 문제가 아닙니다 */
const POLL_MS = 20 * 60 * 1000;

function attach(sub: Subscription): IcsSource {
  const existing = icsSources.get(sub.id);
  if (existing) return existing;
  const src = new IcsSource(sub);
  icsSources.set(sub.id, src);
  registerSource(src);
  return src;
}

/** 받아 온 뒤 상태를 화면과 파일에 반영합니다 */
async function syncOne(sub: Subscription): Promise<void> {
  // 받아 오는 데 몇 초가 걸립니다. 그 사이 연결을 해제했으면 되살리지 않습니다.
  const connected = () => calendars.list.some((c) => c.id === sub.id);
  if (!connected()) return;
  const after = await attach(sub).sync();
  if (!connected()) {
    await removeJson(sub.id, CALENDAR_CACHE_FILE);
    return;
  }
  calendars.list = calendars.list.map((c) => (c.id === after.id ? after : c));
  await saveSubscriptions(calendars.list);
  await refresh();
}

/** 겹쳐 돌면 같은 캘린더를 두 번 받아 오고 결과가 서로를 덮습니다 */
let syncing = false;

export async function syncCalendars(): Promise<void> {
  if (syncing) return;
  syncing = true;
  try {
    await links.settle();
    // 목록을 먼저 복사해 둡니다. 도는 동안 syncOne이 calendars.list를 갈아
    // 끼우므로, 원본을 그대로 순회하면 중간에 발밑이 바뀝니다.
    for (const sub of [...calendars.list]) await syncOne(sub);
  } finally {
    syncing = false;
  }
}

const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

async function command(name: string, args: Record<string, unknown>): Promise<void> {
  if (!inTauri) throw new Error('앱에서만 캘린더를 연결할 수 있습니다');
  const { invoke } = await import('@tauri-apps/api/core');
  await invoke(name, args);
}

/** 연결하거나 끊다가 만 캘린더의 손잡이. 주소는 적지 않습니다 */
const PENDING_KEY = 'reminder-widget:calendars-pending:v1';

/** 남은 주소를 치우는 규칙은 calendarLink.ts에 있습니다. 여기서는 실제 저장소를 잇습니다 */
const links = calendarLinks<Occurrence[]>({
  async connect(handle, url) {
    if (!inTauri) throw new Error('앱에서만 캘린더를 연결할 수 있습니다');
    const { invoke } = await import('@tauri-apps/api/core');
    return invoke<Occurrence[]>('connect_calendar', {
      handle,
      url,
      backDays: BACK_DAYS,
      aheadDays: AHEAD_DAYS,
    });
  },
  forget: (handle) => command('forget_calendar_url', { handle }),
  dropCache: (id) => removeJsonStrict(id, CALENDAR_CACHE_FILE),
  readPending: async () => (await readJsonStrict<string[]>(PENDING_KEY)) ?? [],
  writePending: (ids) => writeJson(PENDING_KEY, ids),
  connected: connectedIds,
  warn: (message, err) => logWarn(`${message}: ${reasonOf(err)}`),
});

function detach(id: string): void {
  const src = icsSources.get(id);
  if (src) {
    sources.delete(src.id);
    icsSources.delete(id);
  }
  calendars.list = calendars.list.filter((c) => c.id !== id);
}

/**
 * 캘린더를 받아 온 뒤에만 연결합니다. 주소는 자격 증명 저장소에, 목록에는 손잡이만 적습니다.
 *
 * 받아 오지 못한 주소는 어디에도 저장하지 않습니다. 인터넷이 잠깐 끊긴 경우도
 * 같습니다. 입력칸에 그대로 있으니 다시 누르면 됩니다.
 */
export async function addCalendar(url: string, categoryId: string): Promise<void> {
  const id = newSubscriptionId();
  try {
    await links.connect(id, url.trim(), async (found) => {
      const sub: Subscription = { id, label: labelFor(url), categoryId, syncedAt: null };
      const ready = await attach(sub).receive(found);
      calendars.list = [...calendars.list, ready];
      try {
        await saveSubscriptions(calendars.list);
      } catch (err) {
        detach(id);
        throw err;
      }
    });
  } catch (err) {
    throw err instanceof Error ? err : new Error(explainFailure(err, navigator.onLine));
  }
  await refresh();
}

/** 주소까지 지웠으면 true. 못 지웠으면 다음에 켜거나 동기화할 때 다시 지웁니다 */
export async function removeCalendar(id: string): Promise<boolean> {
  try {
    return await links.disconnect(id, async () => {
      const before = calendars.list;
      detach(id);
      try {
        await saveSubscriptions(calendars.list);
      } catch (err) {
        // 파일에는 아직 연결되어 있습니다. 화면만 해제된 것처럼 보이면 안 됩니다.
        calendars.list = before;
        const sub = before.find((c) => c.id === id);
        if (sub) await attach(sub).restore();
        throw err;
      }
    });
  } finally {
    await refresh();
  }
}

/**
 * 주기적으로 받아 옵니다. 해제 함수를 반환.
 *
 * 첫 동기화는 여기서 하지 않고 init이 목록을 읽은 뒤에 합니다. 이 함수는
 * $effect 안에서 불리는데, 여기서 calendars.list를 곧바로 읽으면 그 읽기가
 * effect의 의존성이 됩니다. 동기화 결과는 다시 calendars.list에 쓰이므로 읽고,
 * 쓰고, 다시 도는 고리가 생겨 화면이 멈춥니다. 콜백 안에서 읽는 것은 추적되지
 * 않습니다.
 */
/**
 * 예전 판이 목록에 평문으로 적어 둔 주소를 자격 증명 저장소로 옮깁니다.
 *
 * 옮긴 뒤 목록에서 지웁니다. 저장에 실패하면 그 항목은 손잡이만 남아 쓸 수
 * 없게 되므로, 주소를 그대로 둔 채 다음 실행에서 다시 시도합니다.
 */
async function migrateCalendarUrls(list: Subscription[]): Promise<Subscription[]> {
  if (!list.some((c) => typeof (c as { url?: string }).url === 'string')) return list;

  const moved: Subscription[] = [];
  for (const sub of list) {
    const url = (sub as { url?: string }).url;
    if (!url) {
      moved.push(sub);
      continue;
    }
    try {
      await command('save_calendar_url', { handle: sub.id, url });
      const { url: _gone, ...rest } = sub as Subscription & { url?: string };
      moved.push({ ...rest, label: rest.label ?? labelFor(url) });
    } catch {
      moved.push(sub);
    }
  }
  await saveSubscriptions(moved);
  return moved;
}

export function startCalendarPolling(): () => void {
  const sync = () => void syncCalendars();
  const timer = setInterval(sync, POLL_MS);
  // 로그인하자마자 켜지면 인터넷이 아직 없을 수 있습니다. 붙는 대로 받습니다.
  window.addEventListener('online', sync);
  return () => {
    clearInterval(timer);
    window.removeEventListener('online', sync);
  };
}

/**
 * 마지막으로 실패한 저장.
 *
 * 주제·배율처럼 기다리지 않는 저장이 있습니다. 이름을 한 글자 칠 때마다
 * 디스크를 기다리면 입력이 끊기니까요. 그런데 기다리지 않는 것과 실패를
 * 받지 않는 것을 같이 해 버려서, 실패하면 화면은 이미 바뀐 채로 아무 말이
 * 없었습니다 — 저장된 줄 알고 껐다 켜면 되돌아가 있습니다.
 *
 * 기다리지는 않되 실패는 여기 남깁니다. 화면이 이걸 보고 알립니다.
 */
export const saveFailure = $state({
  last: null as { what: string; reason: string; at: number } | null,
});

/** 기다리지 않는 저장. 실패하면 로그와 화면에 남깁니다 */
function keep(work: Promise<unknown>, what: string): void {
  void work.catch((err) => {
    logError(`${what} 저장 실패`, err);
    saveFailure.last = { what, reason: reasonOf(err), at: Date.now() };
  });
}

export const store = $state({
  tasks: [] as Task[],
  categories: SEED,
  /** 렌더링 기준 시각 */
  now: Date.now(),
});

export interface UndoEntry {
  /**
   * 이 되돌리기 항목 자체의 번호.
   *
   * 할 일 id로는 항목을 가릴 수 없습니다. 반복은 한 줄이 여러 회차를 지나므로
   * 같은 id로 스택에 여러 번 쌓이고, 지운 것을 되살렸다 다시 지워도 그렇게
   * 됩니다. id로 찾으면 스택 맨 아래 것을 지우고 방금 되돌린 것은 그대로 남아,
   * 두 번째 Ctrl+Z가 같은 자리에서 헛돕니다.
   */
  key: number;
  id: string;
  title: string;
  /** 되돌리는 방법이 소스마다 달라서 어디서 왔는지 함께 들고 다닙니다 */
  sourceId: string;
  occurrenceKey: string;
  /**
   * 무엇을 되돌리는가. 셋 다 같은 Ctrl+Z를 쓰지만 되돌리는 길이 다릅니다.
   *
   * complete  — 기록에서 꺼내 살아 있는 목록으로 되돌립니다.
   * delete    — 기록에 없습니다. 스택이 들고 있던 항목을 그대로 도로 넣습니다.
   * occurrence — 반복의 한 회차. 할 일은 지워진 게 아니라 다음 회차로 굴러
   *   갔으므로, 되살릴 것이 아니라 굴러간 것을 되감아야 합니다.
   */
  kind: 'complete' | 'delete' | 'occurrence';
  /**
   * 지운 항목 또는 굴리기 직전의 모습.
   *
   * 삭제한 것을 완료 기록에 넣어 두고 거기서 꺼내는 방법도 있지만, 그러면
   * 기록이 거짓말을 하게 됩니다. 기록은 '한 일'이고 지운 것은 하지 않은
   * 일입니다. 되돌리기 스택은 어차피 이 실행 동안만 사는 값이라, 지운 항목을
   * 여기 들고 있는 편이 맞습니다.
   *
   * 반복에서는 '굴리기 전의 마감과 남은 횟수'를 여기 담습니다. 그 둘만 도로
   * 넣으면 되감기가 끝납니다.
   */
  task?: Task;
  /**
   * 기록에 적힌 id. 반복일 때만 할 일 id와 다릅니다.
   *
   * 반복은 회차마다 기록이 한 줄씩 쌓이는데 살아 있는 줄은 하나뿐이라,
   * 기록을 할 일 id로 적으면 두 번째 완료가 첫 번째 기록을 덮어씁니다.
   */
  archiveId?: string;
}

const UNDO_DEPTH = 10;

/**
 * 되돌리기 스택.
 *
 * 화면의 7초 팝업과 역할이 다릅니다. 팝업은 '방금 잘못 눌렀다'를 즉시
 * 알아채게 하는 장치고, 이 스택은 한참 뒤에 깨달았을 때를 위한 것입니다.
 * 체크하면 카드가 곧바로 사라지는 즉시성이 완료를 보상으로 만드는데,
 * 되돌릴 방법이 7초뿐이면 그 즉시성이 도리어 부담이 됩니다.
 *
 * 세션 안에서만 유지합니다. 앱을 껐다 켠 뒤의 Ctrl+Z가 어제 끝낸 일을
 * 되살리면 그건 되돌리기가 아니라 사고입니다. 더 오래된 것도 완료 기록에는
 * 그대로 남아 있으니, 나중에 기록 화면에서 되살리는 편이 맞습니다.
 */
export const undo = $state({ stack: [] as UndoEntry[] });

/**
 * 앱을 켤 때 한 번.
 *
 * 이전 버전이 localStorage에 남긴 데이터를 파일로 옮깁니다. 업데이트로 저장
 * 위치가 바뀌는 건 사용자 사정이 아니므로, 쓰던 할 일과 주제가 그대로 따라와야
 * 합니다. 그 다음 지난 실행이 완료 처리 도중에 죽어 양쪽에 남은 항목을
 * 정리합니다.
 *
 * 둘 다 시작할 때 한 번 할 일입니다 — refresh는 체크할 때마다 불립니다.
 */
export async function init(): Promise<void> {
  await migrateFromLocalStorage([TASK_KEY, CAT_KEY, SEED_KEY, ZOOM_KEY, PER_PAGE_KEY]);
  await refresh();
  await drainCompleted();
  await pruneArchive(new Set(store.tasks.map((t) => t.id)));

  const savedHeight = await readJson<number>(PANEL_HEIGHT_KEY);
  if (typeof savedHeight === 'number' && savedHeight > 0) view.panelHeight = savedHeight;

  const savedZoom = await readJson<number>(ZOOM_KEY);
  if (savedZoom && ZOOM_STEPS.includes(savedZoom)) view.zoom = savedZoom;
  else setZoom(pickZoomForScreen());

  calendars.list = await migrateCalendarUrls(await loadSubscriptions());

  // 이 세션이 무엇을 읽고 시작했는지 남깁니다. 화면과 파일이 갈라졌을 때
  // 이 한 줄이 있고 없고가 하루 차이였습니다.
  logInfo(
    `시작: 주제 ${store.categories.map((c) => c.name).join('/')} | 할 일 ${
      store.tasks.length
    }건 | 구독 ${calendars.list.length}개`
  );

  // 붙이면서 지난 실행에서 받아 둔 일정을 되살리고, 그것까지 담아 한 번 더
  // 훑습니다. 위의 refresh는 캘린더 소스가 아직 붙기 전이라 로컬 할 일만
  // 봤습니다. 이게 없으면 켤 때마다 캘린더가 비어 있다가 첫 받아오기가
  // 성공해야 채워집니다.
  await Promise.all(calendars.list.map((sub) => attach(sub).restore()));
  if (calendars.list.length > 0) await refresh();
  // 목록을 읽은 뒤라야 받을 캘린더를 압니다. 먼저 부르면 다음 차례는 20분 뒤입니다.
  void syncCalendars();

  const savedPerPage = await readJson<number>(PER_PAGE_KEY);
  if (savedPerPage) view.perPage = Math.max(1, Math.min(theme.layout.maxTopicsPerPage, savedPerPage));
}

/**
 * 첫 실행 배율.
 *
 * 다른 위젯들이 하는 방식과 같습니다 — 화면 크기로 한 번 고르고, 그 뒤로는
 * 사용자가 정한 값이 이깁니다. 켤 때마다 다시 고르면 외부 모니터를 꽂거나
 * 뺄 때마다 위젯이 제멋대로 바뀌고, 사용자가 맞춰 둔 값을 덮어쓰는 건 더
 * 나쁩니다.
 *
 * 흔한 1080p는 100% 그대로 둡니다. 손봐야 하는 건 양 끝입니다 — 배율 150%
 * 노트북은 논리 해상도가 1280×720이라 같은 위젯이 화면 절반을 먹고, 4K에서는
 * 반대로 너무 작습니다.
 */
function pickZoomForScreen(): number {
  const h = typeof window === 'undefined' ? 1080 : (window.screen?.availHeight ?? 1080);
  if (h < 800) return 0.85;
  if (h < 1300) return 1;
  if (h < 1700) return 1.15;
  return 1.3;
}

/**
 * 화면 배율.
 *
 * 창 크기와 별개의 값입니다. 창은 계속 내용을 따라가야 합니다 — 할 일이 늘면
 * 기둥이 자라고 창이 거기 맞습니다. 창 크기로 배율을 정하면 두 방향이 서로를
 * 밀어 드래그가 튕기고, 무엇보다 '스크롤 없이 한 창에 다 보인다'가 깨집니다.
 * 창이 고정된 채 내용만 늘면 넘치는 수밖에 없기 때문입니다.
 *
 * 노트북에서 보통 필요한 건 확대가 아니라 축소입니다. Windows 배율 150%
 * 노트북은 논리 해상도가 1280×720이라 같은 위젯이 화면의 절반을 먹습니다.
 */
export const ZOOM_STEPS: number[] = [0.75, 0.85, 1, 1.15, 1.3, 1.5];

/**
 * 배율과 '한 번에 보일 주제 수'를 함께 둡니다.
 *
 * 둘 다 "얼마나 보일까"라는 한 가지 질문에 대한 답이고, 데이터가 아니라 이
 * 컴퓨터에서 보는 방식이라 같은 자리에 있는 게 맞습니다.
 */
export const view = $state({
  zoom: 1,
  perPage: theme.layout.topicsPerPage,
  /**
   * 손으로 정한 위젯 높이. null이면 화면 비율을 따릅니다.
   *
   * **화면 픽셀**로 둡니다. CSS 픽셀로 두면 배율을 바꿀 때마다 창이 들썩입니다 —
   * 배율은 '얼마나 크게'를 정하는 값이지 '얼마나 큰 자리를 차지할지'를 정하는
   * 값이 아닙니다. 자동값(화면의 55%)이 이미 그 규칙이라 같은 자리에 맞춥니다.
   */
  panelHeight: null as number | null,
});

/**
 * 위젯 높이를 정합니다. 화면 픽셀, null이면 자동.
 *
 * 상한은 화면의 80%입니다. 바탕화면 위젯이 화면을 다 덮으면 그건 위젯이
 * 아닙니다. 하한은 따로 두지 않습니다 — 레이아웃이 이미 구역마다 최소치를
 * 떼어 두므로, 아무리 낮춰도 각 구역에 한 장은 남고 그 아래로는 안 줄어듭니다.
 */
export function setPanelHeight(next: number | null): void {
  if (next === null) {
    view.panelHeight = null;
    keep(removeJson(PANEL_HEIGHT_KEY), '위젯 높이');
    return;
  }
  // 창이 숨어 있으면 availHeight가 0으로 옵니다. 그걸 그대로 쓰면 상한이
  // 0이 되어 어떤 값을 넣어도 최소치로 눌립니다.
  const screen =
    (typeof window === 'undefined'
      ? 0
      : window.screen?.availHeight || window.innerHeight) || 1080;
  const clamped = Math.round(
    Math.max(theme.layout.minColumnHeight, Math.min(screen * theme.layout.maxHeightCap, next))
  );
  view.panelHeight = clamped;
  // 끄는 동안 매 프레임 디스크를 기다리면 손이 끊겨 따라옵니다.
  keep(writeJson(PANEL_HEIGHT_KEY, clamped), '위젯 높이');
}

export function setPerPage(n: number): void {
  const clamped = Math.max(1, Math.min(theme.layout.maxTopicsPerPage, Math.round(n)));
  view.perPage = clamped;
  keep(writeJson(PER_PAGE_KEY, clamped), '한 화면 주제 수');
}

export function setZoom(next: number): void {
  const z = ZOOM_STEPS.includes(next) ? next : 1;
  view.zoom = z;
  // 화면은 즉시 바뀌고 저장은 뒤따릅니다. 휠을 굴릴 때마다 디스크를
  // 기다리게 하면 배율이 끊겨 따라옵니다.
  keep(writeJson(ZOOM_KEY, z), '배율');
}

/** delta는 -1(축소) 또는 +1(확대) */
export function nudgeZoom(delta: number): void {
  const here = ZOOM_STEPS.indexOf(view.zoom);
  const from = here < 0 ? ZOOM_STEPS.indexOf(1) : here;
  setZoom(ZOOM_STEPS[Math.max(0, Math.min(ZOOM_STEPS.length - 1, from + delta))]);
}

/**
 * 이전 버전이 살아 있는 목록에 남긴 완료 항목을 기록으로 옮깁니다.
 *
 * 예전에는 완료가 completedAt 표시일 뿐이라 같은 파일에 그대로 쌓였습니다.
 * 그대로 두면 화면에는 안 보이면서 체크할 때마다 함께 다시 쓰이는 짐이 되고,
 * 주제를 지우면 닿을 수도 없어집니다. 한 번만 훑어 옮깁니다.
 */
async function drainCompleted(): Promise<void> {
  const done = store.tasks.filter((t) => t.completedAt !== null);
  if (done.length === 0) return;

  for (const task of done) {
    const categoryName = store.categories.find((c) => c.id === task.categoryId)?.name ?? '';
    await archiveTask({ ...task, completedAt: task.completedAt ?? Date.now(), categoryName });
    await source.remove?.(task.id);
  }
  await refresh();
}

/**
 * 저장된 것을 다시 읽어옵니다.
 *
 * 우리가 소유한 소스는 완료한 항목이 이미 목록에서 빠져 있습니다. 남의 소스는
 * 피드가 매번 전부를 돌려주므로, 완료 표시를 보고 여기서 걸러냅니다.
 */
/**
 * 주제가 사라진 할 일을 첫 주제로 데려옵니다.
 *
 * 레인은 있는 주제만 훑습니다. 그래서 없는 주제를 가리키는 할 일은 파일에
 * 멀쩡히 있으면서도 화면 어디에도 안 나오고, 사용자는 그것이 저장되지
 * 않았다고 생각합니다. 지워진 것도 아니어서 되찾을 방법도 없습니다.
 *
 * 저장된 목록을 실제로 읽어 왔을 때만 손댑니다. 읽기가 실패하면 씨앗 목록이
 * 그대로 남는데, 그걸 기준으로 미아를 가리면 멀쩡한 할 일을 전부 엉뚱한
 * 주제로 옮겨 버립니다.
 */
async function adoptOrphans(loaded: boolean): Promise<boolean> {
  if (!loaded) return false;
  const home = store.categories[0]?.id;
  if (!home) return false;

  const known = new Set(store.categories.map((c) => c.id));
  const lost = (await source.list()).filter((t) => !known.has(t.categoryId));
  if (lost.length === 0) return false;

  for (const t of lost) await source.update?.(t.id, { categoryId: home });
  logWarn(`주제가 없어진 할 일 ${lost.length}건을 '${store.categories[0].name}'으로 데려왔습니다`);
  return true;
}

const inTurn = serial();

/** 겹치면 먼저 읽기 시작한 쪽이 나중에 끝나 예전 목록으로 되돌릴 수 있습니다 */
export function refresh(): Promise<void> {
  return inTurn(readAll);
}

async function readAll(): Promise<void> {
  const saved = await readJson<Category[]>(CAT_KEY);
  const loaded = Boolean(saved && saved.length > 0);
  if (loaded) store.categories = saved!;
  await adoptOrphans(loaded);

  // 구독 일정은 고쳐 쓸 수 없으니, 주제가 없어졌으면 보여 줄 자리만 옮깁니다.
  const known = new Set(store.categories.map((c) => c.id));
  const home = store.categories[0]?.id;
  const housed = (t: Task): Task =>
    loaded && home && !known.has(t.categoryId) ? { ...t, categoryId: home } : t;

  const overlay = await loadOverlay();
  const lists = await Promise.all(
    [...sources.values()].map(async (src) => {
      const items = await src.list();
      if (src.writable) return items;
      return items.filter((t) => !overlay[overlayKey(occurrenceOf(t))]).map(housed);
    })
  );
  store.tasks = lists.flat();
}

/** 가져오기가 할 일 목록을 직접 쓰는 동안과 쓴 뒤에 부릅니다(transfer.ts) */
export const holdTasks = <T>(job: () => Promise<T>) => local.hold(job);
export const forgetTasks = () => local.forget();

/** 예시 항목을 한 번만 넣기 위한 표시 */
export async function wasSeeded(): Promise<boolean> {
  // 못 읽었으면 던집니다. '아직'으로 읽으면 쓰던 사람에게 예시가 쏟아집니다.
  return (await readJsonStrict<boolean>(SEED_KEY)) === true;
}

export async function markSeeded(): Promise<void> {
  await writeJson(SEED_KEY, true);
}

/**
 * 폭 상한이 풀린 뒤 처음 켠 것인가. 물어본 순간 '아니오'가 됩니다.
 *
 * 화면 오른쪽에 붙여 둔 위젯은 넓어진 만큼 화면 밖으로 나갑니다. 그 한 번만
 * 안으로 들입니다 — 매번 들이면 일부러 걸쳐 둔 사람의 자리를 켤 때마다 옮깁니다.
 */
export async function firstWideLanes(): Promise<boolean> {
  if (await readJson<boolean>(WIDE_LANES_KEY)) return false;
  await writeJson(WIDE_LANES_KEY, true);
  return true;
}

export async function addTask(input: NewTask): Promise<void> {
  await source.add?.(input);
  await refresh();
}

/**
 * 완료 — 살아 있는 목록에서 빼서 기록으로 옮깁니다.
 *
 * 지우지 않습니다. 체크하면 카드가 즉시 사라지는데 그 즉시성이 완료를 보상으로
 * 만들고, 확인 절차를 넣으면 그 감각이 죽습니다. 대신 사라진 것이 어디에도
 * 없는 게 아니라 기록으로 옮겨 갔을 뿐이라서 언제든 되돌릴 수 있습니다.
 */
export async function completeTask(task: Task): Promise<void> {
  const src = sourceOf(task);
  const at = Date.now();

  if (src.writable) {
    // 우리 것 — 기록으로 옮깁니다.
    //
    // 기록에 먼저 쓰고 살아 있는 목록에서 뺍니다. 그 사이에 죽으면 양쪽에
    // 남는데, init이 살아 있는 쪽을 남기므로 최악이 '한 번 더 체크'입니다.
    // 순서를 뒤집으면 최악이 '사라짐'입니다.
    const categoryName = store.categories.find((c) => c.id === task.categoryId)?.name ?? '';
    const rolled = task.repeat ? rollRepeat(task.due, task.repeat, at) : null;

    await archiveTask({ ...task, id: archiveIdOf(task), completedAt: at, categoryName });

    if (rolled) {
      // 반복은 지우지 않고 다음 회차로 굴립니다. 같은 줄이 계속 살아 있으므로
      // 레인에는 언제나 한 장입니다.
      await src.update?.(task.id, { due: rolled.due, repeat: rolled.repeat });
      // 알림은 할 일 id로 보낸 기록을 남깁니다. 굴린 뒤에도 그 기록이 남아
      // 있으면 다음 회차는 마감이 코앞이어도 두 번 다시 울리지 않습니다.
      await forgetTask(task.id);
    } else {
      await src.remove?.(task.id);
    }

    pushUndo({
      id: task.id,
      title: task.title,
      sourceId: src.id,
      occurrenceKey: occurrenceOf(task),
      kind: task.repeat ? 'occurrence' : 'complete',
      task: task.repeat ? task : undefined,
      archiveId: task.repeat ? archiveIdOf(task) : undefined,
    });

    await refresh();
    return;
  }

  // 남의 것 — 옮겨도 다음 폴링에 되살아나므로 표시만 남깁니다.
  await markDone(occurrenceOf(task), at);

  pushUndo({
    id: task.id,
    title: task.title,
    sourceId: src.id,
    occurrenceKey: occurrenceOf(task),
    kind: 'complete',
  });

  await refresh();
}

let undoSeq = 0;

function pushUndo(entry: Omit<UndoEntry, 'key'>): void {
  undo.stack.push({ ...entry, key: ++undoSeq });
  if (undo.stack.length > UNDO_DEPTH) undo.stack.shift();
}

/**
 * 완료를 되돌립니다.
 *
 * 완료할 때 갈라졌던 경로를 그대로 되짚습니다 — 우리 것은 기록에서 꺼내
 * 되돌리고, 남의 것은 표시만 지웁니다. 표시를 지우면 다음 목록에서 다시
 * 나타납니다.
 */
export async function undoEntry(entry: UndoEntry): Promise<boolean> {
  /**
   * 반복의 한 회차 — 되살리는 게 아니라 되감습니다.
   *
   * 완료하면 할 일이 사라지는 게 아니라 다음 회차로 굴러갑니다. 그래서
   * 되돌리기도 기록에서 꺼내 오는 것이 아니라 굴러간 마감과 남은 횟수를 도로
   * 넣는 일입니다. 계열의 마지막 회차였다면 줄 자체가 빠졌으니 그때는 도로
   * 넣습니다 — insert가 원래 id를 지키므로 되살린 것이 예전 자신입니다.
   */
  if (entry.kind === 'occurrence') {
    const before = entry.task;
    if (!before) return false;

    const live = store.tasks.some((t) => t.id === before.id);
    if (live) await source.update?.(before.id, { due: before.due, repeat: before.repeat });
    else await source.insert?.(before);

    // 기록을 지우는 것은 살아 있는 쪽을 되돌린 다음입니다. 순서가 반대면 그
    // 사이에 죽었을 때 그 회차가 양쪽 어디에도 없습니다.
    if (entry.archiveId) await dropArchived(entry.archiveId);
    await forgetTask(before.id);

    const i = undo.stack.findIndex((e) => e.key === entry.key);
    if (i >= 0) undo.stack.splice(i, 1);
    await refresh();
    return true;
  }

  // 지운 것은 기록에 없습니다. 스택이 들고 있던 항목을 그대로 도로 넣습니다 —
  // insert는 add와 달리 원래 id를 지키므로, 되살린 항목이 예전 자신입니다.
  if (entry.kind === 'delete') {
    if (!entry.task) return false;
    await source.insert?.(entry.task);
    // 되살아났으니 알림도 다시 받을 수 있어야 합니다.
    await forgetTask(entry.id);
    const i = undo.stack.findIndex((e) => e.key === entry.key);
    if (i >= 0) undo.stack.splice(i, 1);
    await refresh();
    return true;
  }

  const src = sources.get(entry.sourceId);
  if (src && !src.writable) {
    await clearDone(entry.occurrenceKey);
    await forgetTask(entry.id);
    const i = undo.stack.findIndex((e) => e.key === entry.key);
    if (i >= 0) undo.stack.splice(i, 1);
    await refresh();
    return true;
  }
  return restoreTask(entry.id);
}

/** 기록에서 꺼내 되살립니다. 기록에 없으면 false */
export async function restoreTask(id: string): Promise<boolean> {
  const entry = await findArchived(id);
  if (!entry) return false;

  // 살아 있는 목록에 먼저 넣고 기록에서 뺍니다.
  // 반대로 하면 그 사이에 죽었을 때 할 일이 어디에도 없습니다.
  await source.insert?.(toTask(entry));
  await dropArchived(id);

  // 되살아났으니 알림도 다시 받을 수 있어야 합니다. 보낸 기록을 그대로 두면
  // 되돌린 할 일은 마감이 코앞이어도 두 번 다시 울리지 않습니다.
  await forgetTask(id);

  const i = undo.stack.findIndex((e) => e.id === id);
  if (i >= 0) undo.stack.splice(i, 1);

  await refresh();
  return true;
}

/** 가장 최근 완료부터 되돌립니다. 되돌린 항목을 반환하고, 없으면 null */
export async function undoLast(): Promise<UndoEntry | null> {
  while (undo.stack.length > 0) {
    const entry = undo.stack[undo.stack.length - 1];
    // 성공하면 restoreTask가 스택에서 빼 줍니다.
    // 기록에 없는 항목은 되돌릴 것이 없으니 스택에서만 버리고 다음으로 넘어갑니다.
    if (await undoEntry(entry)) return entry;
    undo.stack.pop();
  }
  return null;
}

/**
 * 이미 있는 할 일을 고칩니다.
 *
 * 완료와 달리 기록으로 옮기지 않습니다. 고치는 것은 "이 일이 원래 이랬다"는
 * 정정이지 "했다"가 아니라서, 지난 기록에 남길 것이 없습니다.
 */
export async function updateTask(
  id: string,
  patch: Partial<Omit<Task, 'id'>>
): Promise<void> {
  const before = store.tasks.find((t) => t.id === id);
  await source.update?.(id, patch);
  // 마감이 바뀌었으면 알림도 새로 받아야 합니다.
  if (patch.due !== undefined && patch.due !== before?.due) await forgetTask(id);
  await refresh();
}

/**
 * 이번 회차만 건너뜁니다.
 *
 * 완료와 다릅니다 — 한 것으로 치지 않으므로 기록에 남기지 않습니다. 이번 주
 * 수업이 휴강이면 그 주는 한 일도 안 한 일도 아니고, 그냥 없던 회차입니다.
 * 기록에 넣으면 나중에 '몇 번 했나'를 셀 때 거짓말이 됩니다.
 *
 * 삭제와도 다릅니다. 계열은 그대로 살아서 다음 회차로 굴러갑니다.
 *
 * 마지막 회차를 건너뛰면 남는 것이 없어 줄이 사라집니다. 그때도 되돌릴 수
 * 있게 스택에 넣어 둡니다 — 건너뛰기는 되돌리기가 쉬워야 부담 없이 누릅니다.
 */
export async function skipOccurrence(task: Task): Promise<void> {
  if (!task.repeat) return;
  const src = sourceOf(task);
  if (!src.writable) return;

  const before: Task = { ...task };
  const rolled = rollRepeat(task.due, task.repeat, Date.now());

  if (rolled) await src.update?.(task.id, { due: rolled.due, repeat: rolled.repeat });
  else await src.remove?.(task.id);

  // 굴린 뒤에도 '보냈다'는 기록이 남아 있으면 다음 회차는 마감이 코앞이어도
  // 두 번 다시 울리지 않습니다.
  await forgetTask(task.id);

  pushUndo({
    id: task.id,
    title: task.title,
    sourceId: src.id,
    occurrenceKey: occurrenceOf(task),
    // 되돌리는 길은 완료한 회차와 같습니다 — 굴러간 것을 되감으면 됩니다.
    // 기록에 넣은 것이 없으니 지울 기록도 없습니다.
    kind: 'occurrence',
    task: before,
  });

  await refresh();
}

/**
 * 반복을 끝냅니다. 카드는 남고 규칙만 뗍니다.
 *
 * 끝을 정하지 않은 반복('계속')에는 반드시 나가는 문이 있어야 합니다. 횟수를
 * 미리 아는 경우가 드물어 기본값이 '계속'인데, 그만두는 방법이 삭제뿐이면
 * 사용자는 아직 안 한 이번 회차까지 같이 버려야 합니다.
 *
 * 그래서 지우지 않고 규칙만 뗍니다 — 화면에 있던 카드는 평범한 할 일 한 장이
 * 되어 그대로 남고, 체크하면 다음 회차 없이 끝납니다.
 */
export async function endRepeat(task: Task): Promise<void> {
  if (!task.repeat) return;
  await source.update?.(task.id, { repeat: undefined });
  await refresh();
}

/**
 * 지웁니다 — 그리고 되돌릴 수 있습니다.
 *
 * 확인 절차를 두지 않습니다. 완료가 한 번에 되는데 삭제만 두 번 눌러야 하면
 * 그건 다른 물건처럼 느껴집니다. 둘 다 즉시 일어나고 둘 다 Ctrl+Z로 돌아오는
 * 편이, 확인 창을 띄우는 것보다 오히려 안전합니다 — 확인 창은 읽지 않고 누르는
 * 습관을 만들지만 되돌리기는 실제로 되돌립니다.
 */
export async function removeTask(task: Task): Promise<void> {
  await source.remove?.(task.id);

  pushUndo({
    id: task.id,
    title: task.title,
    sourceId: sourceOf(task).id,
    occurrenceKey: occurrenceOf(task),
    kind: 'delete',
    task,
  });

  await refresh();
}

export function saveCategories(next: Category[]): void {
  store.categories = next;
  // 화면은 즉시 바뀌고 저장은 뒤따릅니다. 이름을 한 글자 칠 때마다
  // 디스크 쓰기를 기다리게 하면 입력이 끊깁니다.
  keep(writeJson(CAT_KEY, next), '주제');
}

const NEW_TOPIC = '새 주제';

/**
 * 새 주제의 이름을 짓습니다.
 *
 * 지금 있는 '새 주제 N' 중 가장 큰 번호의 다음을 씁니다. 개수를 세면 안 됩니다 —
 * 1·2·3에서 2를 지우고 추가하면 개수는 2라 '새 주제 3'이 나와 이미 있는 것과
 * 겹칩니다. 남아 있는 번호만 보면 지운 순서와 무관하게 항상 새 이름이 나옵니다.
 */
function nextTopicName(): string {
  const numbered = new RegExp(`^${NEW_TOPIC}\\s+(\\d+)$`);
  const highest = store.categories.reduce((max, c) => {
    const found = numbered.exec(c.name.trim());
    return found ? Math.max(max, Number(found[1])) : max;
  }, 0);
  return `${NEW_TOPIC} ${highest + 1}`;
}

export function addCategory(name = nextTopicName()): string {
  const id = 'cat-' + Math.random().toString(36).slice(2, 8);
  const order = store.categories.reduce((m, c) => Math.max(m, c.order), -1) + 1;
  saveCategories([...store.categories, { id, name, order }]);
  return id;
}

export function renameCategory(id: string, name: string): void {
  saveCategories(store.categories.map((c) => (c.id === id ? { ...c, name } : c)));
}

/** delta는 -1(왼쪽) 또는 +1(오른쪽). 이웃과 순서를 맞바꿉니다. */
export function moveCategory(id: string, delta: number): void {
  const sorted = [...store.categories].sort((a, b) => a.order - b.order);
  const i = sorted.findIndex((c) => c.id === id);
  const j = i + delta;
  if (i < 0 || j < 0 || j >= sorted.length) return;
  [sorted[i], sorted[j]] = [sorted[j], sorted[i]];
  saveCategories(sorted.map((c, idx) => ({ ...c, order: idx })));
}

/**
 * 비어 있을 때만 지웁니다. 할 일이 남은 주제를 지우면 그 데이터를 잃는데,
 * 되돌릴 방법이 없습니다. 삭제를 막는 편이 안전하고 설명도 필요 없습니다.
 *
 * 완료 기록은 막지 않습니다 — 기록에는 완료 시점의 주제 이름이 함께 들어 있어서
 * 주제가 사라져도 그때 무슨 일이었는지 그대로 읽힙니다. 예전에는 완료 항목이
 * 살아 있는 목록에 남아 있어서, 주제를 지우면 닿을 수 없는 고아가 됐습니다.
 */
export function removeCategory(id: string): boolean {
  if (store.tasks.some((t) => t.categoryId === id)) return false;
  // 지금 일정이 없는 캘린더도 다음 갱신에 일정을 가져올 수 있습니다.
  if (calendars.list.some((c) => c.categoryId === id)) return false;
  if (store.categories.length <= 1) return false;
  saveCategories(store.categories.filter((c) => c.id !== id));
  return true;
}

/**
 * 시계.
 *
 * setInterval만 믿으면 절전/최대 절전에서 복귀했을 때 조용히 깨집니다.
 * 기대 경과 시간보다 훨씬 많이 흘렀으면 전체를 다시 읽습니다.
 * (Tauri 껍데기를 씌우면 여기에 창 포커스·시스템 resume 이벤트를 더 붙이세요)
 */
export function startClock(intervalMs = 30_000): () => void {
  let last = Date.now();

  const tick = () => {
    const real = Date.now();
    const drifted = real - last > intervalMs * 3;
    last = real;
    store.now = real;
    if (drifted) void refresh();
  };

  const timer = setInterval(tick, intervalMs);
  const onWake = () => {
    if (!document.hidden) tick();
  };

  document.addEventListener('visibilitychange', onWake);
  window.addEventListener('focus', onWake);

  return () => {
    clearInterval(timer);
    document.removeEventListener('visibilitychange', onWake);
    window.removeEventListener('focus', onWake);
  };
}

