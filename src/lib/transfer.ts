import { ARCHIVE_KEY, forgetArchiveCache, holdArchive } from './archive';
import {
  BackupError,
  mergeBackup,
  parseBackup,
  serializeBackup,
  type Backup,
  type Merged,
} from './backup';
import { logError, logInfo, reasonOf } from './log';
import { holdOverlay, loadOverlay, OVERLAY_KEY } from './overlay';
import {
  ARCHIVE_FILE,
  MAIN_FILE,
  readJsonStrict,
  removeJson,
  writeJson,
} from './persist';
import { loadSettings, SETTINGS_KEY, type Settings } from './settings';
import { calendars, CAT_KEY, forgetTasks, holdTasks, refresh, SEED, store, TASK_KEY } from './store.svelte';
import type { ArchivedTask, Category, Task } from './types';

/**
 * 할 일을 파일로 내보내고 다시 들입니다.
 *
 * 무엇을 어떻게 합칠지는 backup.ts가 정합니다. 여기서는 읽고, 쓰고, 도중에
 * 실패하면 되돌립니다.
 */

const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

async function save(command: string, text: string): Promise<string> {
  const { invoke } = await import('@tauri-apps/api/core');
  return invoke<string>(command, { text });
}

/**
 * 파일에서 다시 읽어 모읍니다. 하나라도 못 읽으면 던집니다.
 *
 * 화면에 있는 목록을 쓰지 않습니다. 화면은 못 읽은 것을 빈 목록으로 보여 주는데,
 * 그걸 내보내면 빈 파일을 백업이라고 믿게 됩니다.
 */
async function snapshot() {
  const [categories, tasks, archive, saved, calendarDone] = await Promise.all([
    readJsonStrict<Category[]>(CAT_KEY),
    readJsonStrict<Task[]>(TASK_KEY),
    readJsonStrict<ArchivedTask[]>(ARCHIVE_KEY, ARCHIVE_FILE),
    readJsonStrict<Partial<Settings>>(SETTINGS_KEY),
    loadOverlay(Date.now(), true),
  ]);
  return {
    categories: categories && categories.length > 0 ? categories : null,
    tasks: tasks ?? [],
    archive: archive ?? [],
    // 아는 값만 고르는 일은 loadSettings가 합니다.
    settings: saved ? { ...(await loadSettings()) } : null,
    calendarDone,
  };
}

function toText(now: Awaited<ReturnType<typeof snapshot>>): string {
  const text = serializeBackup(
    {
      ...now,
      categories: now.categories ?? store.categories,
      exportedAt: Date.now(),
      calendarCount: calendars.list.length,
    },
    __APP_VERSION__
  );
  // 다시 읽히지 않는 파일을 백업이라고 내주지 않습니다.
  parseBackup(text);
  return text;
}

/** 다운로드 폴더에 저장하고 파일 이름을 돌려줍니다 */
export async function exportBackup(): Promise<string> {
  if (!inTauri) throw new Error('앱에서만 내보낼 수 있습니다');
  return save('export_backup', toText(await snapshot()));
}

/** 이보다 크면 우리 파일이 아닙니다. 할 일 만 건이 3MB쯤입니다 */
const MAX_BYTES = 50 * 1024 * 1024;

export async function readBackupFile(file: File): Promise<Backup> {
  if (file.size > MAX_BYTES) throw new BackupError('GravityDue에서 내보낸 파일이 아닙니다.');
  return parseBackup(await file.text());
}

type Step = { key: string; file: string; before: unknown; after: unknown };

/** 저장소는 칸의 순서를 지키지 않으므로 순서를 맞춰 견줍니다 */
function canonical(value: unknown): string {
  return JSON.stringify(value, (_, v) =>
    v && typeof v === 'object' && !Array.isArray(v)
      ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => (a < b ? -1 : 1)))
      : v
  );
}

async function onDisk(key: string, file: string, want: unknown): Promise<boolean> {
  try {
    return canonical(await readJsonStrict(key, file)) === canonical(want);
  } catch {
    return false;
  }
}

/**
 * 차례로 쓰다가 실패하면 쓴 것을 되돌립니다.
 *
 * 순서에 뜻이 있습니다. 주제가 먼저입니다 — 할 일이 먼저 들어간 채로 앱이 죽으면
 * 다음에 켤 때 갈 곳 없는 할 일로 보고 첫 주제로 몰아넣습니다.
 */
async function writeAll(steps: Step[], keptAt: string): Promise<void> {
  const tried: Step[] = [];
  try {
    for (const step of steps) {
      tried.push(step);
      await writeJson(step.key, step.after, step.file);
    }
  } catch (err) {
    let undone = true;
    for (const { key, file, before } of tried.reverse()) {
      try {
        if (before === null) await removeJson(key, file);
        else await writeJson(key, before, file);
      } catch (again) {
        // 쓰기가 막힌 파일은 되돌려 쓰는 것도 막힙니다. 그래도 처음부터 안 바뀌었으면
        // 되돌릴 것이 없습니다. 디스크를 다시 읽어 확인합니다.
        if (await onDisk(key, file, before)) continue;
        undone = false;
        logError(`가져오기 되돌리기 실패 (${file}/${key})`, again);
      }
    }
    throw new Error(
      undone
        ? `저장하지 못해 가져오기 전으로 되돌렸습니다: ${reasonOf(err)}`
        : `저장하지 못했고 되돌리지도 못했습니다. 가져오기 전의 할 일은 ${keptAt}에 있습니다: ${reasonOf(err)}`
    );
  }
}

/**
 * 할 일, 완료 기록, 완료 표시를 쓰는 다른 일을 모두 세워 둡니다.
 *
 * 읽은 뒤 쓰기 전에 할 일이 하나 더 적히면, 그 할 일을 모르는 목록으로 덮습니다.
 */
const holdAll = <T>(job: () => Promise<T>) => holdTasks(() => holdArchive(() => holdOverlay(job)));

/** 겹쳐 돌면 둘 다 같은 옛 목록에 더해 한쪽이 사라집니다 */
let importing = false;

export async function importBackup(
  backup: Backup
): Promise<{ added: Merged['added']; settings: Settings }> {
  if (importing) throw new Error('이미 가져오는 중입니다');
  importing = true;
  try {
    const added = await holdAll(() => merge(backup)).finally(refresh);
    return { added, settings: await loadSettings() };
  } finally {
    importing = false;
  }
}

async function merge(backup: Backup): Promise<Merged['added']> {
  const now = await snapshot();
  // 쓰기 전에 지금 모습을 남깁니다. 이걸 못 남기면 시작하지 않습니다.
  const keptAt = inTauri ? await save('keep_before_import', toText(now)) : '';

  const next = mergeBackup(
    { ...now, calendarTopics: calendars.list.map((c) => c.categoryId) },
    SEED,
    backup
  );
  const main = (key: string, before: unknown, after: unknown): Step => ({
    key,
    file: MAIN_FILE,
    before,
    after,
  });
  try {
    const steps = [
      main(CAT_KEY, now.categories, next.categories),
      { key: ARCHIVE_KEY, file: ARCHIVE_FILE, before: now.archive, after: next.archive },
      main(TASK_KEY, now.tasks, next.tasks),
      main(OVERLAY_KEY, now.calendarDone, next.calendarDone),
      ...(next.settings ? [main(SETTINGS_KEY, now.settings, next.settings)] : []),
    ];
    await writeAll(steps, keptAt);
  } finally {
    forgetArchiveCache();
    forgetTasks();
  }
  const { tasks, categories, archive } = next.added;
  logInfo(`가져오기: 할 일 ${tasks}건 | 주제 ${categories}개 | 완료 기록 ${archive}건`);
  return next.added;
}
