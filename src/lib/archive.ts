import { ARCHIVE_FILE, readJsonStrict, writeJson } from './persist';
import { serial } from './serial';
import type { ArchivedTask, Task } from './types';

/**
 * 완료 기록을 담는 곳.
 *
 * 완료는 삭제가 아닙니다. 체크한 할 일은 살아 있는 목록에서 빠져나와 이 파일로
 * 옮겨 갈 뿐이고, 지워지지 않습니다. 나중에 완료 기록 화면이나 통계를 붙일 때
 * 필요한 재료가 여기 쌓입니다.
 *
 * 기록은 마감이 아니라 완료 순으로 봅니다. 배열 끝이 가장 최근에 끝낸 일입니다.
 */

export const ARCHIVE_KEY = 'reminder-widget:archive:v1';

let cache: ArchivedTask[] | null = null;
const inTurn = serial();
/** 도는 동안 기록을 고치는 다른 일은 기다립니다(가져오기) */
export const holdArchive = inTurn;

// 읽기에 실패하면 던집니다. 여기서 '기록이 없다'로 넘어가면 다음 완료가
// 지난 기록을 통째로 덮어씁니다.
async function read(): Promise<ArchivedTask[]> {
  cache ??= (await readJsonStrict<ArchivedTask[]>(ARCHIVE_KEY, ARCHIVE_FILE)) ?? [];
  return cache;
}

/** 파일이 다른 길로 바뀌었을 때(가져오기) */
export function forgetArchiveCache(): void {
  cache = null;
}

async function write(entries: ArchivedTask[]): Promise<void> {
  // 쓰기에 성공한 뒤에 바꿉니다. 거꾸로면 실패한 기록이 다음 저장에 섞입니다.
  await writeJson(ARCHIVE_KEY, entries, ARCHIVE_FILE);
  cache = entries;
}

/** 완료 순. 마지막이 가장 최근입니다 */
export async function listArchive(): Promise<ArchivedTask[]> {
  // 보여 주기만 하는 자리라 못 읽으면 빈 목록으로 둡니다. 쓰는 쪽은 던집니다.
  try {
    return [...(await read())];
  } catch {
    return [];
  }
}

export async function archiveTask(entry: ArchivedTask): Promise<void> {
  // 같은 id가 이미 있으면 최신 기록으로 갈아 끼웁니다. 완료 → 되돌리기 →
  // 다시 완료를 반복해도 기록이 불어나지 않아야 합니다.
  await inTurn(async () => write([...(await read()).filter((e) => e.id !== entry.id), entry]));
}

export async function findArchived(id: string): Promise<ArchivedTask | null> {
  return (await read()).find((e) => e.id === id) ?? null;
}

export async function dropArchived(id: string): Promise<void> {
  await inTurn(async () => {
    const entries = await read();
    if (!entries.some((e) => e.id === id)) return;
    await write(entries.filter((e) => e.id !== id));
  });
}

/**
 * 살아 있는 목록과 겹치는 기록을 정리합니다.
 *
 * 완료 처리는 '아카이브에 쓰기 → 살아 있는 목록에서 지우기' 두 단계라, 그
 * 사이에 앱이 죽으면 같은 항목이 양쪽에 남습니다. 그때는 살아 있는 쪽을
 * 진짜로 칩니다 — 최악의 결과가 '한 번 더 체크해야 함'이어야지 '사라짐'이면
 * 안 됩니다.
 */
export async function pruneArchive(liveIds: Set<string>): Promise<void> {
  await inTurn(async () => {
    const entries = await read();
    const kept = entries.filter((e) => !liveIds.has(e.id));
    if (kept.length !== entries.length) await write(kept);
  });
}

/** 기록에서 할 일만 꺼냅니다. 주제 이름 스냅샷은 기록 쪽에 남습니다 */
export function toTask(entry: ArchivedTask): Task {
  return {
    id: entry.id,
    title: entry.title,
    due: entry.due,
    categoryId: entry.categoryId,
    createdAt: entry.createdAt,
    completedAt: null,
    // 반복 규칙은 따라와야 합니다. 기록에서 되살린 할 일이 반복을 잃으면,
    // 되돌리기가 한 회차를 되살리는 대신 계열 전체를 끊어 버립니다.
    repeat: entry.repeat,
  };
}
