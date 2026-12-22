/**
 * 내보내기·가져오기 명세. `npm run test:backup` 으로 실행합니다.
 *
 * 지키려는 것 셋입니다.
 *  1. 빈 곳에 가져오면 내보낸 그대로 돌아온다.
 *  2. 지금 있는 것은 하나도 잃거나 바뀌지 않는다.
 *  3. 이상한 파일은 통째로 거절한다 — 반쯤 읽고 성공이라고 하지 않는다.
 */
import { BackupError, mergeBackup, parseBackup, serializeBackup } from './backup.ts';
import type { Backup, Current } from './backup.ts';
import type { ArchivedTask, Category, Task } from './types.ts';

let pass = 0;
let fail = 0;
const check = (label: string, got: unknown, want: unknown) => {
  const g = JSON.stringify(got);
  const w = JSON.stringify(want);
  if (g === w) {
    pass++;
    console.log(`  ok   ${label}`);
  } else {
    fail++;
    console.log(`  FAIL ${label}`);
    console.log(`         got  ${g}`);
    console.log(`         want ${w}`);
  }
};

const T0 = new Date(2026, 11, 22, 10).getTime();
const DAY = 24 * 60 * 60 * 1000;

const SEED: Category[] = [
  { id: 'study', name: '업무', order: 0 },
  { id: 'life', name: '생활', order: 1 },
];
const cat = (id: string, name: string, order: number): Category => ({ id, name, order });
const task = (id: string, categoryId: string, more: Partial<Task> = {}): Task => ({
  id,
  title: `할 일 ${id} <&"> 😀`,
  due: T0 + DAY,
  categoryId,
  createdAt: T0,
  completedAt: null,
  ...more,
});
const done = (id: string, categoryId: string, at: number): ArchivedTask => ({
  ...task(id, categoryId),
  completedAt: at,
  categoryName: '업무',
});

const backup: Backup = {
  exportedAt: T0,
  calendarCount: 2,
  categories: [cat('study', '학교', 0), cat('cat-a', '동아리', 1)],
  tasks: [
    task('t1', 'study'),
    task('t2', 'cat-a', {
      repeat: { unit: 'week', every: 2, left: null, weekdays: [1, 3], atMinutes: 600 },
    }),
  ],
  archive: [done('d1', 'study', T0 - 2 * DAY), done('d2', 'cat-a', T0 - DAY)],
  settings: { notify: true, nightAlerts: false },
  calendarDone: { 'uid-1@2026': T0 },
};
const empty: Current = {
  categories: null,
  tasks: [],
  archive: [],
  settings: null,
  calendarDone: {},
  calendarTopics: [],
};
let made = 0;
const merge = (current: Current, b = backup) => mergeBackup(current, SEED, b, () => `new-${++made}`);
const names = (list: Category[]) => list.map((c) => c.name).join('/');

// ---- 파일을 거쳐도 그대로인가 ----
const text = serializeBackup(backup, '0.9.0');
check('쓰고 읽으면 같다', parseBackup(text), backup);
check('BOM이 붙어도 읽는다', parseBackup('\uFEFF' + text), backup);
check(
  'Gravitask에서 내보낸 파일도 읽는다',
  parseBackup(text.replace('gravitydue-backup', 'gravitask-backup')),
  backup
);

// ---- 빈 곳에 가져오기 ----
const fresh = merge(empty, parseBackup(text));
check('빈 곳 — 주제', fresh.categories, backup.categories);
check('빈 곳 — 할 일', fresh.tasks, backup.tasks);
check('빈 곳 — 완료 기록', fresh.archive, backup.archive);
check('빈 곳 — 설정', fresh.settings, backup.settings);
check('빈 곳 — 캘린더 완료 표시', fresh.calendarDone, backup.calendarDone);
check('빈 곳 — 더한 수', fresh.added, { categories: 2, tasks: 2, archive: 2 });

// ---- 막 설치해 예시 할 일만 있는 곳 ----
const sample = merge({ ...empty, tasks: [task('s1', 'study'), task('s2', 'life')] });
check('예시가 놓인 기본 주제는 남는다', names(sample.categories), '학교/동아리/생활');
check('예시도 남는다', sample.tasks.map((t) => t.id), ['s1', 's2', 't1', 't2']);
check(
  '캘린더가 놓인 기본 주제도 남는다',
  names(merge({ ...empty, calendarTopics: ['life'] }).categories),
  '학교/동아리/생활'
);

// ---- 쓰던 곳에 가져오기 ----
const mine: Current = {
  categories: [cat('cat-x', '동아리', 0), cat('study', '회사', 1)],
  tasks: [task('t1', 'study', { title: '여기서 고친 제목' }), task('m1', 'cat-x')],
  archive: [done('m2', 'study', T0 - 1.5 * DAY)],
  settings: { notify: false, nightAlerts: true },
  calendarDone: { 'uid-1@2026': T0 + 5 },
  calendarTopics: [],
};
const into = merge(mine);
check('여기 할 일은 그대로고 앞에 있다', into.tasks.slice(0, 2), mine.tasks);
check('같은 이름의 주제에 놓는다', into.tasks[2].categoryId, 'cat-x');
check('기본 주제라도 이름이 다르면 따로 둔다', names(into.categories), '동아리/회사/학교');
check(
  '따로 둔 주제로 기록도 옮긴다',
  into.archive.find((t) => t.id === 'd1')?.categoryId,
  into.categories[2].id
);
check('기록은 완료한 순서다', into.archive.map((t) => t.id), ['d1', 'm2', 'd2']);
check('설정은 여기 것을 지킨다', into.settings, mine.settings);
check('완료 표시는 여기 것이 이긴다', into.calendarDone['uid-1@2026'], T0 + 5);

const again = merge({ ...mine, ...into, calendarTopics: [] });
check('두 번 가져와도 늘지 않는다', again.added, { categories: 0, tasks: 0, archive: 0 });
check('두 번 가져와도 같다', { ...again, added: null }, { ...into, added: null });

const renamed = merge({ ...mine, categories: [cat('cat-a', '새 이름', 0)], tasks: [] });
check('여기서 바꾼 주제 이름을 지킨다', names(renamed.categories), '새 이름/학교');

// ---- 완료한 것은 되살리지 않는다 ----
const finished = merge({ ...mine, tasks: [], archive: [done('t1', 'study', T0)] });
check('내보낸 뒤 완료한 할 일', finished.tasks.map((t) => t.id), ['t2']);
const occurrence = merge({ ...mine, tasks: [], archive: [done(`t2@${T0 + DAY}`, 'cat-x', T0)] });
check('내보낸 뒤 완료한 회차', occurrence.tasks.map((t) => t.id), ['t1']);
const earlier = merge({ ...mine, tasks: [], archive: [done(`t2@${T0 - DAY}`, 'cat-x', T0)] });
check('지난 회차만 완료했으면 되찾는다', earlier.tasks.map((t) => t.id), ['t1', 't2']);
const alive = merge({ ...mine, tasks: [task('d1', 'study')] });
check('살아 있는 할 일은 기록에 넣지 않는다', alive.archive.some((t) => t.id === 'd1'), false);

// ---- 이상한 파일 ----
const reject = (label: string, input: string) => {
  try {
    parseBackup(input);
    check(label, '읽힘', '거절');
  } catch (err) {
    check(label, err instanceof BackupError, true);
  }
};
const broken = (change: (raw: any) => void) => {
  const raw = JSON.parse(text);
  change(raw);
  return JSON.stringify(raw);
};
reject('빈 파일', '');
reject('잘린 파일', text.slice(0, text.length - 40));
reject('다른 JSON', '{"tasks":[]}');
reject('배열', '[]');
reject('저장 파일을 그대로', '{"reminder-widget:tasks:v1":[]}');
reject('더 새로운 판', broken((r) => (r.version = 2)));
reject('할 일 목록이 없음', broken((r) => delete r.tasks));
reject('주제가 하나도 없음', broken((r) => (r.categories = [])));
reject('마감이 글자', broken((r) => (r.tasks[1].due = '내일')));
reject('마감이 날짜 범위를 넘음', broken((r) => (r.tasks[0].due = 1e300)));
reject('제목이 없음', broken((r) => delete r.tasks[0].title));
reject('같은 id가 둘', broken((r) => (r.tasks[1].id = 't1')));
reject('완료된 것이 할 일에 있음', broken((r) => (r.tasks[0].completedAt = T0)));
reject('완료 시각이 없는 기록', broken((r) => (r.archive[0].completedAt = null)));
reject('모르는 반복 단위', broken((r) => (r.tasks[1].repeat.unit = 'year')));
reject('간격이 0인 반복', broken((r) => (r.tasks[1].repeat.every = 0)));
reject('설정 값이 글자', broken((r) => (r.settings.notify = 'yes')));

const noisy = parseBackup(broken((r) => (r.tasks[0].url = 'https://secret.example')));
check('모르는 칸은 버린다', noisy.tasks[0], backup.tasks[0]);

console.log(`\n${pass} passed, ${fail} failed`);
if (fail > 0) process.exitCode = 1;
