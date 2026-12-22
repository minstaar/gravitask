// 확장자를 붙입니다 — 테스트를 번들러 없이 node로 바로 돌립니다 (layout.ts와 같은 이유)
import { archiveIdOf } from './repeat.ts';
import type { Repeat } from './repeat.ts';
import type { ArchivedTask, Category, Task } from './types.ts';

/**
 * 내보낸 파일의 모양과, 그것을 지금 데이터에 합치는 규칙.
 *
 * 파일과 화면은 건드리지 않습니다. 읽고 쓰는 일은 transfer.ts가 합니다.
 *
 * **덮어쓰지 않고 합칩니다.** 가져오기가 필요한 자리는 셋입니다 — 새 PC로 옮길 때,
 * 잃은 할 일을 되찾을 때, 설치본과 스토어 버전으로 갈라진 데이터를 모을 때.
 * 셋째에서 덮어쓰면 한쪽을 통째로 잃습니다. 앞의 둘은 합쳐도 결과가 같습니다.
 * 그래서 규칙은 하나입니다: 지금 있는 것은 지우지도 고치지도 않고, 파일에만
 * 있는 것을 더합니다.
 */

const FORMAT = 'gravitydue-backup';
/** 이름을 바꾸기 전(Gravitask 1.0.x)에 내보낸 파일. 계속 읽습니다 */
const OLD_FORMAT = 'gravitask-backup';
const VERSION = 1;

/** 알림 설정. settings.ts의 Settings와 같은 모양이지만 값은 여기서 검사합니다 */
export type SettingFlags = Record<string, boolean>;

export interface BackupData {
  categories: Category[];
  tasks: Task[];
  archive: ArchivedTask[];
  settings: SettingFlags | null;
  /**
   * 완료 표시를 해 둔 캘린더 일정. `일정 회차` → 완료 시각.
   *
   * 열쇠가 캘린더 쪽의 일정 ID라, 캘린더를 다시 등록해도 표시가 살아납니다.
   */
  calendarDone: Record<string, number>;
}

export interface Backup extends BackupData {
  exportedAt: number;
  /**
   * 등록해 둔 캘린더 수.
   *
   * 주소는 넣지 않습니다. 비공개 ICS 주소는 사실상 비밀번호인데, 이 파일은
   * 메일이나 클라우드로 옮겨 다닐 물건입니다. 다시 등록하라고 알리는 데는
   * 몇 개였는지만 있으면 됩니다.
   */
  calendarCount: number;
}

export function serializeBackup(backup: Backup, appVersion: string): string {
  return JSON.stringify({ format: FORMAT, version: VERSION, appVersion, ...backup }, null, 2);
}

/* ---------- 읽기 ---------- */

/** 메시지를 화면에 그대로 띄웁니다 */
export class BackupError extends Error {}

type Raw = Record<string, unknown>;

const isObject = (v: unknown): v is Raw => typeof v === 'object' && v !== null && !Array.isArray(v);
const isTime = (v: unknown): v is number =>
  typeof v === 'number' && Number.isFinite(v) && Math.abs(v) <= 8.64e15;
const isId = (v: unknown): v is string => typeof v === 'string' && v.length > 0;
const isIntIn = (v: unknown, lo: number, hi: number): v is number =>
  Number.isInteger(v) && (v as number) >= lo && (v as number) <= hi;

/**
 * 하나라도 이상하면 파일 전체를 거절합니다.
 *
 * 읽을 수 있는 것만 골라 들이면 무엇이 빠졌는지 사용자가 알 수 없습니다. 잘린
 * 파일을 '복원 성공'이라고 말하는 셈입니다.
 */
function bad(where: string): never {
  throw new BackupError(`파일이 손상됐습니다 (${where}). 아무것도 바꾸지 않았습니다.`);
}

function parseRepeat(v: unknown, where: string): Repeat {
  if (!isObject(v)) return bad(where);
  const { unit, every, weekdays, monthDay, atMinutes, left } = v;
  if (unit !== 'day' && unit !== 'week' && unit !== 'month') return bad(where);
  if (!isIntIn(every, 1, 1000)) return bad(where);
  if (left != null && !isIntIn(left, 0, Number.MAX_SAFE_INTEGER)) return bad(where);
  const repeat: Repeat = { unit, every, left: left ?? null };
  if (weekdays !== undefined) {
    if (!Array.isArray(weekdays) || !weekdays.every((d) => isIntIn(d, 0, 6))) return bad(where);
    repeat.weekdays = weekdays;
  }
  if (monthDay !== undefined) {
    if (!isIntIn(monthDay, 1, 31)) return bad(where);
    repeat.monthDay = monthDay;
  }
  if (atMinutes !== undefined) {
    if (!isIntIn(atMinutes, 0, 1439)) return bad(where);
    repeat.atMinutes = atMinutes;
  }
  return repeat;
}

/** 아는 칸만 옮깁니다. 모르는 칸을 그대로 들이면 저장 파일에 영영 남습니다 */
function parseTask(v: unknown, where: string): Task {
  if (!isObject(v)) return bad(where);
  const { id, title, due, categoryId, createdAt, completedAt, repeat } = v;
  if (!isId(id) || typeof title !== 'string' || !isTime(due)) return bad(where);
  if (!isId(categoryId) || !isTime(createdAt)) return bad(where);
  if (completedAt !== null && !isTime(completedAt)) return bad(where);
  const task: Task = { id, title, due, categoryId, createdAt, completedAt };
  // 저장할 때 undefined와 없음은 같습니다. null은 우리가 쓴 적 없는 값입니다.
  if (repeat !== undefined) task.repeat = parseRepeat(repeat, where);
  return task;
}

function parseList<T extends { id: string }>(
  v: unknown,
  what: string,
  one: (item: unknown, where: string) => T
): T[] {
  if (!Array.isArray(v)) return bad(what);
  const list = v.map((item, i) => one(item, `${what} ${i + 1}번째`));
  if (new Set(list.map((x) => x.id)).size !== list.length) return bad(`${what} 중복`);
  return list;
}

export function parseBackup(text: string): Backup {
  let raw: unknown;
  try {
    // 메모장으로 열었다 저장하면 앞에 BOM이 붙습니다.
    raw = JSON.parse(text.replace(/^\uFEFF/, ''));
  } catch {
    throw new BackupError('GravityDue에서 내보낸 파일이 아니거나 손상됐습니다.');
  }
  if (!isObject(raw) || (raw.format !== FORMAT && raw.format !== OLD_FORMAT)) {
    throw new BackupError('GravityDue에서 내보낸 파일이 아닙니다.');
  }
  if (!isIntIn(raw.version, 1, Number.MAX_SAFE_INTEGER)) return bad('버전');
  if (raw.version > VERSION) {
    throw new BackupError('더 새로운 버전에서 내보낸 파일입니다. GravityDue를 업데이트해 주세요.');
  }

  const categories = parseList(raw.categories, '주제', (v, where) => {
    if (!isObject(v) || !isId(v.id) || typeof v.name !== 'string') return bad(where);
    if (typeof v.order !== 'number' || !Number.isFinite(v.order)) return bad(where);
    return { id: v.id, name: v.name, order: v.order };
  });
  if (categories.length === 0) return bad('주제');

  const tasks = parseList(raw.tasks, '할 일', (v, where) => {
    const task = parseTask(v, where);
    return task.completedAt === null ? task : bad(where);
  });
  const archive = parseList(raw.archive, '완료 기록', (v, where) => {
    const task = parseTask(v, where);
    const { categoryName } = v as Raw;
    if (task.completedAt === null || typeof categoryName !== 'string') return bad(where);
    return { ...task, completedAt: task.completedAt, categoryName };
  });

  let settings: SettingFlags | null = null;
  if (raw.settings !== null) {
    if (!isObject(raw.settings)) return bad('설정');
    if (!Object.values(raw.settings).every((v) => typeof v === 'boolean')) return bad('설정');
    settings = raw.settings as SettingFlags;
  }

  if (!isObject(raw.calendarDone) || !Object.values(raw.calendarDone).every(isTime)) {
    return bad('캘린더 완료 표시');
  }
  if (!isTime(raw.exportedAt)) return bad('내보낸 시각');
  if (!isIntIn(raw.calendarCount, 0, Number.MAX_SAFE_INTEGER)) return bad('캘린더 수');

  return {
    exportedAt: raw.exportedAt,
    calendarCount: raw.calendarCount,
    categories,
    tasks,
    archive,
    settings,
    calendarDone: raw.calendarDone as Record<string, number>,
  };
}

/* ---------- 합치기 ---------- */

/**
 * 지금 이 PC의 데이터.
 *
 * categories와 settings의 null은 '여기서 정한 적이 없다'입니다. 그때는 파일의
 * 값을 그대로 씁니다. 정한 적이 있으면 여기 것을 지킵니다.
 */
export interface Current extends Omit<BackupData, 'categories'> {
  categories: Category[] | null;
  /** 구독 캘린더가 놓인 주제들. 빼면 일정이 갈 곳을 잃습니다 */
  calendarTopics: string[];
}

export interface Merged extends BackupData {
  added: { categories: number; tasks: number; archive: number };
}

const byOrder = (list: Category[]) => [...list].sort((a, b) => a.order - b.order);
const newTopicId = () => 'cat-' + Math.random().toString(36).slice(2, 8);

/** 파일의 주제를 어디에 놓을지 정합니다. ids는 `파일의 주제 id` → `놓일 주제 id` */
function mergeCategories(
  current: Current,
  seed: Category[],
  backup: Backup,
  makeId: () => string
): { categories: Category[]; ids: Map<string, string>; added: number } {
  const ids = new Map<string, string>();
  const incoming = byOrder(backup.categories);

  if (current.categories === null) {
    // 기본 주제는 고른 적이 없으므로, 무언가 놓여 있을 때만 남깁니다.
    const used = new Set([...current.tasks.map((t) => t.categoryId), ...current.calendarTopics]);
    const taken = new Set(incoming.map((c) => c.id));
    const kept = seed.filter((c) => used.has(c.id) && !taken.has(c.id));
    return { categories: [...incoming, ...kept], ids, added: incoming.length };
  }

  const mine = byOrder(current.categories);
  const seedIds = new Set(seed.map((c) => c.id));
  const extra: Category[] = [];
  for (const c of incoming) {
    const sameId = mine.find((m) => m.id === c.id);
    const sameName = mine.find((m) => m.name.trim() === c.name.trim());
    if (sameId && sameId.name.trim() === c.name.trim()) continue;
    if (sameName) {
      // 갈라진 두 데이터에서 같은 이름의 주제를 따로 만들었을 때
      ids.set(c.id, sameName.id);
    } else if (sameId && !seedIds.has(c.id)) {
      // 같은 주제의 이름을 바꾼 것입니다. 여기 이름을 지킵니다.
    } else if (sameId) {
      // 기본 주제의 id는 모든 PC가 같습니다. 이름이 다르면 다른 주제로 봅니다.
      const id = makeId();
      ids.set(c.id, id);
      extra.push({ ...c, id });
    } else {
      extra.push(c);
    }
  }
  return { categories: [...mine, ...extra], ids, added: extra.length };
}

export function mergeBackup(
  current: Current,
  seed: Category[],
  backup: Backup,
  makeId: () => string = newTopicId
): Merged {
  const { categories, ids, added } = mergeCategories(current, seed, backup, makeId);
  const placed = <T extends Task>(t: T): T => ({
    ...t,
    categoryId: ids.get(t.categoryId) ?? t.categoryId,
  });

  const liveHere = new Set(current.tasks.map((t) => t.id));
  const doneHere = new Set(current.archive.map((t) => t.id));

  // 내보낸 뒤 여기서 완료한 것은 되살리지 않습니다. 반복은 그 회차를 완료했는지로 봅니다.
  const tasks = backup.tasks
    .filter((t) => !liveHere.has(t.id) && !doneHere.has(t.id) && !doneHere.has(archiveIdOf(t)))
    .map(placed);
  // 살아 있는 쪽이 진짜입니다(archive.ts의 pruneArchive와 같은 규칙).
  const live = new Set([...liveHere, ...tasks.map((t) => t.id)]);
  const archive = backup.archive.filter((t) => !doneHere.has(t.id) && !live.has(t.id)).map(placed);

  return {
    categories: categories.map((c, i) => ({ ...c, order: i })),
    tasks: [...current.tasks, ...tasks],
    // 기록은 완료 순입니다. 배열 끝이 가장 최근입니다.
    archive: [...current.archive, ...archive].sort((a, b) => a.completedAt - b.completedAt),
    settings: current.settings ?? backup.settings,
    calendarDone: { ...backup.calendarDone, ...current.calendarDone },
    added: { categories: added, tasks: tasks.length, archive: archive.length },
  };
}
