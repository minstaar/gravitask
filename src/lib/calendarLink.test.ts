/** 캘린더 주소를 남기지 않는 순서의 명세. `npm run test:calendar` 로 실행합니다. */
import assert from 'node:assert/strict';
import { calendarLinks, explainFailure } from './calendarLink.ts';

const SECRET = 'https://calendar.example.invalid/SYNTHETIC-TOKEN/basic.ics';

/** 이 PC에 남는 네 곳을 흉내 냅니다. fail에 적은 일은 실패합니다 */
function machine() {
  const pc = {
    vault: new Map<string, string>(),
    list: [] as string[],
    cache: new Map<string, string>(),
    pending: [] as string[],
  };
  const fail = new Set<string>();
  const warnings: string[] = [];
  const step = (name: string) => {
    if (fail.has(name)) throw new Error(`${name} 실패`);
  };
  const start = () =>
    calendarLinks<string>({
      async connect(id, url) {
        step('fetch');
        pc.vault.set(id, url);
        step('afterSave');
        return '일정';
      },
      async forget(id) {
        step('forget');
        pc.vault.delete(id);
      },
      async dropCache(id) {
        step('dropCache');
        pc.cache.delete(id);
      },
      async readPending() {
        step('readPending');
        return pc.pending;
      },
      async writePending(ids) {
        step('writePending');
        pc.pending = ids;
      },
      async connected() {
        step('connected');
        return [...pc.list];
      },
      warn: (message, err) => warnings.push(`${message} ${String(err)}`),
    });
  const keep = (id: string) => async (found: string) => {
    pc.list.push(id);
    pc.cache.set(id, found);
    if (fail.has('saveList')) {
      pc.list = pc.list.filter((x) => x !== id);
      throw new Error('saveList 실패');
    }
  };
  const drop = (id: string) => async () => {
    pc.list = pc.list.filter((x) => x !== id);
  };
  const empty = () =>
    pc.vault.size === 0 && pc.list.length === 0 && pc.cache.size === 0 && pc.pending.length === 0;
  return { pc, fail, warnings, start, keep, drop, empty };
}

const cases: [string, () => Promise<void>][] = [
  ['연결하면 주소와 목록만 남고 정리할 것은 없다', async () => {
    const m = machine();
    await m.start().connect('a', SECRET, m.keep('a'));
    assert.deepEqual([...m.pc.vault.keys()], ['a']);
    assert.deepEqual(m.pc.list, ['a']);
    assert.deepEqual(m.pc.pending, []);
  }],
  ['받아 오지 못하면 어디에도 남지 않는다', async () => {
    const m = machine();
    m.fail.add('fetch');
    await assert.rejects(m.start().connect('a', SECRET, m.keep('a')), /fetch/);
    assert.ok(m.empty());
  }],
  ['주소를 저장한 뒤 실패해도 어디에도 남지 않는다', async () => {
    for (const at of ['afterSave', 'saveList']) {
      const m = machine();
      m.fail.add(at);
      await assert.rejects(m.start().connect('a', SECRET, m.keep('a')), new RegExp(at));
      assert.ok(m.empty(), at);
    }
  }],
  ['정리할 것을 적지 못하면 주소를 건드리지 않는다', async () => {
    const m = machine();
    m.fail.add('writePending');
    await assert.rejects(m.start().connect('a', SECRET, m.keep('a')), /writePending/);
    assert.ok(m.empty());
  }],
  ['되돌리다 지우지 못한 주소는 다음에 켤 때 지운다', async () => {
    const m = machine();
    m.fail.add('saveList').add('forget');
    await assert.rejects(m.start().connect('a', SECRET, m.keep('a')), /saveList/);
    assert.equal(m.pc.vault.size, 1);
    assert.deepEqual(m.pc.pending, ['a']);
    m.fail.clear();
    await m.start().settle();
    assert.ok(m.empty());
  }],
  ['연결 해제에서 지우지 못하면 false이고, 지워질 때까지 다시 한다', async () => {
    const m = machine();
    await m.start().connect('a', SECRET, m.keep('a'));
    m.fail.add('forget');
    assert.equal(await m.start().disconnect('a', m.drop('a')), false);
    assert.deepEqual(m.pc.list, []);
    assert.equal(m.pc.cache.size, 0, '주소를 못 지워도 받아 둔 일정은 지웁니다');
    await m.start().settle();
    assert.deepEqual(m.pc.pending, ['a'], '또 실패하면 계속 적어 둡니다');
    m.fail.clear();
    await m.start().settle();
    assert.ok(m.empty());
  }],
  ['받아 둔 일정을 지우지 못해도 실패로 본다', async () => {
    const m = machine();
    await m.start().connect('a', SECRET, m.keep('a'));
    m.fail.add('dropCache');
    assert.equal(await m.start().disconnect('a', m.drop('a')), false);
    assert.equal(m.pc.vault.size, 0);
    m.fail.clear();
    await m.start().settle();
    assert.ok(m.empty());
  }],
  ['연결 해제가 되면 아무것도 남지 않는다', async () => {
    const m = machine();
    await m.start().connect('a', SECRET, m.keep('a'));
    assert.equal(await m.start().disconnect('a', m.drop('a')), true);
    assert.ok(m.empty());
  }],
  ['정리는 연결된 캘린더의 주소를 지우지 않는다', async () => {
    const m = machine();
    await m.start().connect('a', SECRET, m.keep('a'));
    m.pc.pending = ['a'];
    await m.start().settle();
    assert.deepEqual([...m.pc.vault.keys()], ['a']);
    assert.deepEqual(m.pc.pending, []);
  }],
  ['구독 목록을 읽지 못하면 아무 주소도 지우지 않는다', async () => {
    const m = machine();
    await m.start().connect('a', SECRET, m.keep('a'));
    m.pc.pending = ['a'];
    m.fail.add('connected');
    await m.start().settle();
    assert.deepEqual([...m.pc.vault.keys()], ['a']);
  }],
  ['연결하는 도중의 정리는 방금 저장한 주소를 지우지 않는다', async () => {
    const m = machine();
    const links = m.start();
    await links.connect('a', SECRET, async (found) => {
      await links.settle();
      assert.deepEqual([...m.pc.vault.keys()], ['a']);
      await m.keep('a')(found);
    });
    assert.deepEqual(m.pc.pending, []);
  }],
  ['정리할 것과 로그에 주소를 적지 않는다', async () => {
    const m = machine();
    m.fail.add('saveList').add('forget').add('dropCache');
    await assert.rejects(m.start().connect('a', SECRET, m.keep('a')));
    assert.ok(m.warnings.length > 0);
    assert.ok(!JSON.stringify([m.pc.pending, m.warnings]).includes('SYNTHETIC-TOKEN'));
  }],
  ['주소가 틀린 것과 잠깐 안 되는 것을 다르게 말한다', async () => {
    const wrong = explainFailure({ kind: 'address', message: '없는 캘린더' }, true);
    const later = explainFailure({ kind: 'temporary', message: '응답 없음' }, true);
    const offline = explainFailure({ kind: 'temporary', message: '응답 없음' }, false);
    assert.match(wrong, /^주소를 확인해 주세요\. 없는 캘린더/);
    assert.match(later, /^지금은 연결할 수 없습니다\. 응답 없음/);
    assert.match(offline, /인터넷에 연결되어 있지 않습니다/);
    assert.ok(!later.includes('주소를 확인해 주세요'));
    assert.equal(explainFailure({ kind: 'storage', message: '저장 못 함' }, true), '저장 못 함');
    assert.equal(explainFailure('알 수 없음', true), '알 수 없음');
  }],
];

for (const [name, run] of cases) {
  try {
    await run();
    console.log(`  ok   ${name}`);
  } catch (err) {
    console.log(`FAIL   ${name}`);
    throw err;
  }
}
console.log('calendar ok');
