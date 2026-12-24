/** 단축키 읽기 명세. `npm run test:shortcut` 으로 실행합니다. */
import assert from 'node:assert/strict';
import { heldKeys, readCombo } from './shortcut.ts';

/** `Ctrl+Alt KeyG`처럼 적습니다 */
const press = (text: string) => {
  const [mods, code] = text.includes(' ') ? text.split(' ') : ['', text];
  return {
    code,
    ctrlKey: mods.includes('Ctrl'),
    altKey: mods.includes('Alt'),
    shiftKey: mods.includes('Shift'),
    metaKey: mods.includes('Meta'),
  };
};

const combos: [string, string][] = [
  ['Ctrl+Alt KeyG', 'Ctrl+Alt+G'],
  ['Shift+Alt+Ctrl KeyK', 'Ctrl+Alt+Shift+K'],
  ['Ctrl+Shift Digit1', 'Ctrl+Shift+1'],
  ['Alt+Shift F11', 'Alt+Shift+F11'],
];
for (const [pressed, keys] of combos) {
  assert.deepEqual(readCombo(press(pressed)), { kind: 'combo', keys }, pressed);
}

for (const pressed of ['Ctrl ControlLeft', 'Ctrl+Alt AltRight', 'Shift ShiftLeft']) {
  assert.equal(readCombo(press(pressed)).kind, 'partial', pressed);
}

// 하나만 누른 조합, Windows 키, Windows가 쓰는 키는 받지 않습니다
for (const pressed of [
  'KeyG',
  'Ctrl KeyC',
  'Alt F4',
  'Ctrl+Alt F12',
  'Ctrl+Alt Delete',
  'Ctrl+Shift Escape',
  'Ctrl+Alt+Meta KeyG',
  'Ctrl+Alt Numpad1',
]) {
  assert.equal(readCombo(press(pressed)).kind, 'bad', pressed);
}

assert.deepEqual(heldKeys(press('Shift+Ctrl KeyA')), ['Ctrl', 'Shift']);
console.log('shortcut ok');
