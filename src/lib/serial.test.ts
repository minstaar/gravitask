/** 한 줄로 세우기 명세. `npm run test:serial` 로 실행합니다. */
import assert from 'node:assert/strict';
import { serial } from './serial.ts';

const later = <T>(value: T, ms: number) => new Promise<T>((r) => setTimeout(() => r(value), ms));

// 읽고 고쳐 쓰는 일이 겹쳐도 하나도 잃지 않습니다. 먼저 시작한 쪽이 더 느립니다.
let saved: number[] = [];
const inTurn = serial();
const add = (n: number) =>
  inTurn(async () => {
    const read = await later(saved, 5 - n);
    if (n === 2) throw new Error('저장 실패');
    saved = [...read, n];
  });
const results = await Promise.allSettled([0, 1, 2, 3, 4].map(add));

assert.deepEqual(saved, [0, 1, 3, 4]);
assert.deepEqual(
  results.map((r) => r.status),
  ['fulfilled', 'fulfilled', 'rejected', 'fulfilled', 'fulfilled']
);
console.log('serial ok');
