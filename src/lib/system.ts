/**
 * 앱 자체에 관한 것들 — 자동 시작, 단축키, 업데이트.
 *
 * 실제 일은 전부 Rust가 합니다. 확인·설치가 프런트와 트레이 두 벌이 되면,
 * 어느 쪽이 무엇을 봤는지 어긋나는 순간 원인을 찾을 수 없게 됩니다. 그래서
 * 여기서는 커맨드를 부르기만 합니다.
 */

import { isMac } from './platform';
import type { ShortcutStatus } from './shortcut';

const inTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export const UPDATE_PROGRESS = 'gravitydue://update-progress';
export const UPDATE_AVAILABLE = 'gravitydue://update-available';

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T | null> {
  if (!inTauri) return null;
  try {
    const { invoke } = await import('@tauri-apps/api/core');
    return await invoke<T>(command, args);
  } catch (err) {
    throw err instanceof Error ? err : new Error(String(err));
  }
}

let storeApp: Promise<boolean> | undefined;

/**
 * Microsoft Store로 설치한 앱인지.
 *
 * 실행 중에 바뀌지 않으므로 한 번만 묻습니다. 못 물었으면 설치본으로 봅니다.
 */
export function isStoreApp(): Promise<boolean> {
  storeApp ??= call<boolean>('is_store_app').then(
    (yes) => yes ?? false,
    () => false
  );
  return storeApp;
}

/** 스토어 버전의 알림. 설치본에서는 알림 플러그인을 씁니다(notify.ts) */
export async function notifyPackaged(title: string, body: string): Promise<void> {
  await call('notify_packaged', { title, body });
}

export async function isAutostartOn(): Promise<boolean> {
  return (await call<boolean>('autostart_enabled')) ?? false;
}

export async function setAutostart(enabled: boolean): Promise<void> {
  await call('set_autostart', { enabled });
}

/** 브라우저 개발 중에는 전역 단축키가 없으므로 null입니다 */
export async function shortcutStatus(): Promise<ShortcutStatus | null> {
  return call<ShortcutStatus>('shortcut_status');
}

/** 못 바꾸면 던집니다. 그때도 쓰던 조합은 그대로 남아 있습니다 */
export async function setShortcut(enabled: boolean, keys: string): Promise<ShortcutStatus | null> {
  return call<ShortcutStatus>('set_shortcut', { enabled, keys });
}

/** 새 버전이 있으면 버전 문자열, 없으면 null */
export async function checkUpdate(): Promise<string | null> {
  return (await call<string | null>('check_update')) ?? null;
}

/** 성공하면 앱이 다시 시작하므로 이 함수는 돌아오지 않습니다 */
export async function installUpdate(): Promise<void> {
  await call('install_update');
}

/**
 * 업데이트가 안 된 이유를 사용자가 할 수 있는 말로 옮깁니다.
 *
 * "Read-only file system (os error 30)"은 개발자에게만 뜻이 있습니다. 받는
 * 사람에게 필요한 것은 무엇이 잘못됐는지가 아니라 무엇을 하면 되는지입니다.
 *
 * 못 알아본 사유는 그대로 보여 줍니다. 읽는 사람이 뜻을 모르더라도 전해 줄
 * 수는 있고, 그게 우리가 원인에 닿는 유일한 길입니다.
 */
export function explainUpdateError(reason: string): string {
  if (/error sending request|timed? ?out|dns|connect/i.test(reason))
    return '업데이트 서버에 연결하지 못했습니다. 인터넷 연결을 확인한 뒤 다시 시도해 주세요.';
  if (/read-only|permission|denied|os error (5|13|30)\b/i.test(reason))
    return isMac
      ? '앱을 바꿀 권한이 없습니다. 응용 프로그램 폴더로 옮긴 뒤 다시 시도해 주세요.'
      : '앱을 바꿀 권한이 없습니다. 최신 설치 파일을 다운로드해 다시 설치해 주세요.';
  if (/signature|verify|minisign/i.test(reason))
    return '다운로드한 파일을 확인하지 못했습니다. 잠시 후 다시 시도해 주세요.';
  return reason;
}

/** 내려받는 동안 진행률(0~100)을 흘려보냅니다. 해제 함수를 반환 */
export async function onUpdateProgress(
  handler: (pct: number | null) => void
): Promise<() => void> {
  if (!inTauri) return () => {};
  const { listen } = await import('@tauri-apps/api/event');
  return listen<number | null>(UPDATE_PROGRESS, (e) => handler(e.payload));
}

/**
 * 배경 확인이 새 버전을 찾으면 알려 줍니다.
 *
 * 예전에는 트레이 메뉴 글자를 바꾸는 것이 유일한 통로였습니다. 그런데 트레이
 * 메뉴는 열어 봐야 보이고, 열어 볼 이유를 모르는 사람에게는 없는 것과
 * 같습니다. 위젯이 직접 한 줄로 말하는 편이 낫습니다.
 */
export async function onUpdateAvailable(
  handler: (version: string) => void
): Promise<() => void> {
  if (!inTauri) return () => {};
  const { listen } = await import('@tauri-apps/api/event');
  return listen<string>(UPDATE_AVAILABLE, (e) => handler(e.payload));
}
