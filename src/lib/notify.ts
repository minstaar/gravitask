import { readJson, readJsonStrict, writeJson } from './persist';
import { serial } from './serial';
import type { Settings } from './settings';
import { isStoreApp, notifyPackaged } from './system';
import type { Category } from './types';
import { theme } from './theme';
import type { Task } from './types';
import { hoursUntil, isNight, MS_HOUR } from './urgency';

/**
 * 마감 알림.
 *
 * 규칙 하나가 이 파일 전체를 지배합니다 — **같은 알림을 두 번 울리지 않는다.**
 * 앱은 며칠씩 켜져 있다가 껐다 켜지기도 하는데, 보낸 기록을 남기지 않으면
 * 켤 때마다 지난 알림이 전부 다시 울립니다. 그 순간 사용자는 알림을 끕니다.
 * 그래서 보낸 것은 파일에 적고, 적힌 것은 다시 보내지 않습니다.
 */

const KEY = 'reminder-widget:notified:v1';

/** 알림을 보내는 시점들 */
type Kind = 'day' | 'hour' | 'over';

const BANDS: { kind: Kind; upper: number; lower: number; label: string }[] = [
  { kind: 'day', upper: 24, lower: 1, label: '24시간 이내 마감' },
  { kind: 'hour', upper: 1, lower: 0, label: '1시간 이내 마감' },
  { kind: 'over', upper: 0, lower: Number.NEGATIVE_INFINITY, label: '마감이 지났습니다' },
];

/**
 * 구간으로 판정하고 시점으로 판정하지 않습니다.
 *
 * "정확히 24시간 전"을 노리면 그 순간에 앱이 꺼져 있었을 때 영영 못 보냅니다.
 * "24시간 안쪽인데 아직 안 보냈으면 보낸다"로 두면 늦게라도 도착합니다.
 * 그래서 문구도 '24시간 전'이 아니라 '24시간 이내 마감'입니다 — 언제 보내든
 * 참인 말이어야 합니다.
 */
function bandOf(hours: number): Kind | null {
  const band = BANDS.find((b) => hours <= b.upper && hours > b.lower);
  return band?.kind ?? null;
}

const labelOf = (kind: Kind) => BANDS.find((b) => b.kind === kind)!.label;

/** 보낸 기록. `할일id|시점` → 보낸 시각 */
type Sent = Record<string, number>;

const markOf = (taskId: string, kind: Kind) => `${taskId}|${kind}`;

/** 야간 예고는 그날 밤에 한 번만 */
const nightMark = (now: number) => `night|${new Date(now).toDateString()}`;

const KEEP_MS = 30 * 24 * MS_HOUR;

async function loadSent(now: number, strict = false): Promise<Sent> {
  const read = strict ? readJsonStrict<Sent> : readJson<Sent>;
  const saved = (await read(KEY)) ?? {};
  // 오래된 기록은 버립니다. 그 할 일은 이미 사라졌고, 남겨 두면 파일만 붑니다.
  const kept: Sent = {};
  for (const [mark, at] of Object.entries(saved)) {
    if (typeof at === 'number' && now - at < KEEP_MS) kept[mark] = at;
  }
  return kept;
}

const inTurn = serial();

/**
 * 보낸 것만 더해 적습니다.
 *
 * 알림을 보내는 동안 할 일의 마감이 바뀌면 그쪽이 기록을 지웁니다(forgetTask).
 * 시작할 때 읽어 둔 기록을 통째로 쓰면 지운 것이 되살아납니다.
 */
async function remember(marks: string[], now: number): Promise<void> {
  await inTurn(async () => {
    const sent = await loadSent(now, true);
    for (const mark of marks) sent[mark] = now;
    await writeJson(KEY, sent);
  });
}

const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

async function send(title: string, body: string): Promise<boolean> {
  if (!inTauri) {
    // 브라우저 개발 중에는 실제로 띄우지 않습니다. 콘솔로 확인합니다.
    console.info('[알림]', title, '—', body);
    return true;
  }
  try {
    if (await isStoreApp()) {
      await notifyPackaged(title, body);
      return true;
    }
    const api = await import('@tauri-apps/plugin-notification');
    let granted = await api.isPermissionGranted();
    if (!granted) granted = (await api.requestPermission()) === 'granted';
    if (!granted) return false;
    api.sendNotification({ title, body });
    return true;
  } catch (err) {
    console.warn('알림을 보내지 못했습니다', err);
    return false;
  }
}

/** "확률론 과제 외 2건" — 무엇인지 하나는 보여야 열어볼 마음이 생깁니다 */
function summarize(titles: string[]): string {
  if (titles.length === 1) return titles[0];
  return `${titles[0]} 외 ${titles.length - 1}건`;
}

/**
 * 한 번에 하나만 돌게 합니다. 틱이 겹치면 같은 알림이 두 번 나갑니다.
 *
 * 다만 빗장에 유효기간을 둡니다. try/finally가 있어도 안에서 '멎으면' —
 * 답이 오지 않는 await 하나면 — finally에 영영 도달하지 못하고, 그 뒤 모든
 * 틱이 첫 줄에서 되돌아갑니다. 시계는 멀쩡히 도는데 알림만 그 프로세스가
 * 죽을 때까지 안 갑니다. 껐다 켜기 전에는 회복할 방법이 없습니다.
 *
 * 영영 조용한 것보다 한 번 겹치는 편이 낫습니다.
 */
let runningSince = 0;
let runToken = 0;
const STUCK_MS = 60_000;

/**
 * 어느 주제의 일인지 앞에 붙입니다.
 *
 * 알림만 보고는 '확률론 과제 3'이 학업인지 알바인지 알 수 없습니다. 주제는
 * 위젯에서 레인 머리가 말해 주지만, 알림은 위젯 밖으로 나가는 유일한 통로라
 * 스스로 설명해야 합니다.
 */
const tagged = (task: Task, names: Map<string, string>) => {
  const topic = names.get(task.categoryId);
  return topic ? `${topic} - ${task.title}` : task.title;
};

export async function runNotifications(
  tasks: Task[],
  categories: Category[],
  settings: Settings,
  now: number
): Promise<void> {
  if (!settings.notify) return;
  if (runningSince && Date.now() - runningSince < STUCK_MS) return;
  const token = ++runToken;
  runningSince = Date.now();

  try {
    const sent = await loadSent(now);
    const names = new Map(categories.map((c) => [c.id, c.name]));

    const enabled: Record<Kind, boolean> = {
      day: settings.notifyDayBefore,
      hour: settings.notifyHourBefore,
      over: true, // 기한이 지난 것은 알림의 존재 이유라 따로 끄지 않습니다
    };

    /**
     * 야간에 조용히 할지 정합니다.
     *
     * 조용히 한다고 기록을 남기지는 않습니다. 그래야 아침에 깨어날 때 밀린
     * 것들이 한꺼번에 묶여 나갑니다 — 지금 보낸 척하고 넘기면 영영 못 봅니다.
     */
    const quiet = !settings.nightAlerts && isNight(new Date(now));

    // 이번에 보내야 할 것들을 시점별로 모읍니다.
    type Due = { mark: string; title: string };
    const pending: Record<Kind, Due[]> = { day: [], hour: [], over: [] };

    for (const task of tasks) {
      if (task.completedAt !== null) continue;
      const kind = bandOf(hoursUntil(task.due, now));
      if (!kind || !enabled[kind]) continue;
      const mark = markOf(task.id, kind);
      if (sent[mark]) continue;
      pending[kind].push({ mark, title: tagged(task, names) });
    }

    if (quiet) {
      // 잠들기 전에 한 번은 알려 줍니다. 새벽 3시 마감을 조용히 놓치면
      // 미루기가 아니라 누락입니다.
      const mark = nightMark(now);
      const overnight = tasks.filter(
        (t) => t.completedAt === null && hoursUntil(t.due, now) > 0 && hoursUntil(t.due, now) <= 12
      );
      if (!sent[mark] && overnight.length > 0) {
        const titles = overnight.map((t) => tagged(t, names));
        if (await send('밤사이 마감', `${summarize(titles)} — 아침에 다시 알려 드립니다`)) {
          await remember([mark], now);
        }
      }
      return;
    }

    /**
     * 하나면 그 항목을, 여럿이면 묶어서 보냅니다.
     *
     * 껐다 켰을 때 밀린 알림이 스무 개 쏟아지면 그건 알림이 아니라 소음입니다.
     * 묶는 조건을 '껐다 켰는지'가 아니라 '한 번에 몇 개인지'로 두면, 콜드
     * 스타트든 마감이 몰린 시각이든 같은 규칙으로 처리됩니다.
     */
    for (const { kind } of BANDS) {
      const due = pending[kind];
      if (due.length === 0) continue;
      // 제목이 이미 '24시간 이내 마감'이라고 말하므로 본문은 무엇인지만 답합니다.
      // 보내는 데 성공한 것만 적습니다. 못 보낸 것을 적으면 영영 안 갑니다.
      if (await send(labelOf(kind), summarize(due.map((d) => d.title)))) {
        await remember(due.map((d) => d.mark), now);
      }
    }
  } finally {
    // 멎었던 실행이 뒤늦게 끝나며 지금 도는 것의 빗장을 풀지 않게 합니다.
    if (token === runToken) runningSince = 0;
  }
}

/** 완료를 되돌리면 다시 알림을 받을 수 있어야 합니다 */
export async function forgetTask(taskId: string): Promise<void> {
  await inTurn(async () => {
    const sent = (await readJsonStrict<Sent>(KEY)) ?? {};
    let changed = false;
    for (const kind of ['day', 'hour', 'over'] as Kind[]) {
      if (sent[markOf(taskId, kind)]) {
        delete sent[markOf(taskId, kind)];
        changed = true;
      }
    }
    if (changed) await writeJson(KEY, sent);
  });
}

/** 야간 판정에 쓰는 시간대 (설정 화면 안내용) */
export const nightWindow = () => ({
  from: theme.night.startHour,
  to: theme.night.endHour,
});
