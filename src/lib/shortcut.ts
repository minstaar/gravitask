/**
 * 단축키를 바꿀 때 누른 키를 읽습니다.
 *
 * 등록과 저장은 Rust가 합니다(shortcut.rs). 받아 주는 조합의 규칙은 양쪽이 같고,
 * 마지막 판단은 Rust가 합니다. 여기서는 누르는 동안 바로 답하려고 한 번 더 봅니다.
 */

/** 설정 화면에 보일 상태. shortcut.rs의 Status와 같은 모양입니다 */
export interface ShortcutStatus {
  enabled: boolean;
  /** `Ctrl+Alt+G` 꼴 */
  keys: string;
  defaultKeys: string;
  /** 지금 실제로 듣고 있는지. 켜 두었어도 다른 프로그램이 쥐고 있으면 false입니다 */
  active: boolean;
  problem: string | null;
}

export const SHORTCUT_RULE =
  'Ctrl, Alt, Shift 중 두 개 이상과 글자, 숫자, F1~F11 중 하나를 함께 눌러 주세요.';

type Pressed = Pick<KeyboardEvent, 'code' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>;

/** 누르고 있는 수식 키. 늘 같은 순서로 적습니다 */
export function heldKeys(e: Pressed): string[] {
  return [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift'].filter((k) => !!k) as string[];
}

/**
 * 글자가 아니라 자리(code)로 읽습니다. 한글 입력 상태에서는 e.key가 'ㅎ'이나
 * 'Process'로 옵니다.
 */
function mainKey(code: string): string | null {
  return /^(?:Key([A-Z])|Digit([0-9])|(F(?:[1-9]|1[01])))$/.exec(code)?.slice(1).find(Boolean) ?? null;
}

export type Reading =
  | { kind: 'combo'; keys: string }
  /** 아직 수식 키만 눌렀습니다 */
  | { kind: 'partial' }
  | { kind: 'bad' };

export function readCombo(e: Pressed): Reading {
  if (/^(Control|Alt|Shift|Meta)(Left|Right)$/.test(e.code)) return { kind: 'partial' };
  const main = mainKey(e.code);
  const held = heldKeys(e);
  if (!main || e.metaKey || held.length < 2) return { kind: 'bad' };
  return { kind: 'combo', keys: [...held, main].join('+') };
}
