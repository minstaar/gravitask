import { serial } from './serial.ts';

/**
 * 캘린더 주소가 이 PC에 남지 않게 연결하고 끊는 순서.
 *
 * 비공개 주소는 비밀번호나 같습니다. 그래서 규칙이 둘입니다.
 *  - 캘린더를 실제로 받아 온 뒤에만 저장합니다. 이 순서는 Rust(ics.rs)가 지킵니다.
 *  - 지우지 못했으면 못 지웠다고 말하고, 지워질 때까지 다시 시도합니다.
 *
 * 저장소와 구독 목록은 서로 다른 곳이라 한 번에 바꿀 수 없습니다. 그 사이에 앱이
 * 꺼지거나 지우기가 실패하면 목록에 없는 주소가 남는데, 그런 주소는 화면에 보이지
 * 않아 사용자가 지울 방법도 없습니다. 그래서 손대기 전에 손잡이를 '정리할 것'에
 * 적고, 끝나면 뺍니다. 적는 것은 손잡이뿐이고 주소는 적지 않습니다.
 */
export interface LinkStore<Found> {
  /** 받아 온 뒤 주소를 저장합니다. 받지 못하면 저장하지 않고 던집니다 */
  connect(id: string, url: string): Promise<Found>;
  /** 저장된 주소를 지웁니다. 원래 없으면 성공이고, 있는데 못 지우면 던집니다 */
  forget(id: string): Promise<void>;
  /** 받아 둔 일정을 지웁니다. 못 지우면 던집니다 */
  dropCache(id: string): Promise<void>;
  readPending(): Promise<string[]>;
  writePending(ids: string[]): Promise<void>;
  /** 구독 목록에 있는 손잡이. 읽지 못하면 던집니다 — '없음'으로 받으면 멀쩡한 주소를 지웁니다 */
  connected(): Promise<string[]>;
  warn(message: string, err: unknown): void;
}

export function calendarLinks<Found>(io: LinkStore<Found>) {
  const inTurn = serial();
  /** 지금 연결하거나 끊는 중인 것. 정리가 끼어들어 방금 저장한 주소를 지우면 안 됩니다 */
  const busy = new Set<string>();

  const edit = (change: (ids: string[]) => string[]) =>
    inTurn(async () => {
      const ids = await io.readPending();
      const next = change(ids);
      if (next.length !== ids.length) await io.writePending(next);
    });
  const mark = (id: string) => edit((ids) => (ids.includes(id) ? ids : [...ids, id]));
  const unmark = (id: string) => edit((ids) => ids.filter((x) => x !== id));

  /** 주소와 받아 둔 일정을 모두 지웠을 때만 true. 하나를 못 지워도 다른 하나는 지웁니다 */
  async function clear(id: string): Promise<boolean> {
    const results = await Promise.allSettled([io.forget(id), io.dropCache(id)]);
    const failed = results.find((r) => r.status === 'rejected');
    if (failed) {
      io.warn('캘린더 정리 실패', failed.reason);
      return false;
    }
    // 표시를 못 지워도 주소는 지워졌습니다. 다음 정리가 한 번 더 확인하고 뺍니다.
    await unmark(id).catch((err) => io.warn('캘린더 정리 표시 지우기 실패', err));
    return true;
  }

  return {
    /** keep은 구독 목록에 넣는 일입니다. 던지면 연결하지 않은 것으로 되돌립니다 */
    async connect(id: string, url: string, keep: (found: Found) => Promise<void>): Promise<void> {
      busy.add(id);
      try {
        await mark(id);
        try {
          await keep(await io.connect(id, url));
        } catch (err) {
          await clear(id);
          throw err;
        }
        await unmark(id).catch((err) => io.warn('캘린더 정리 표시 지우기 실패', err));
      } finally {
        busy.delete(id);
      }
    },

    /** 주소까지 지웠으면 true. 못 지웠으면 false이고, 다음 정리에서 다시 지웁니다 */
    async disconnect(id: string, drop: () => Promise<void>): Promise<boolean> {
      busy.add(id);
      try {
        await mark(id).catch((err) => io.warn('캘린더 정리 표시 실패', err));
        await drop();
        return await clear(id);
      } finally {
        busy.delete(id);
      }
    },

    /** 지난번에 끝내지 못한 것을 마저 치웁니다. 앱을 켤 때와 동기화할 때마다 부릅니다 */
    async settle(): Promise<void> {
      try {
        const pending = (await io.readPending()).filter((id) => !busy.has(id));
        if (pending.length === 0) return;
        const connected = new Set(await io.connected());
        for (const id of pending) {
          if (busy.has(id)) continue;
          if (connected.has(id)) await unmark(id);
          else await clear(id);
        }
      } catch (err) {
        io.warn('캘린더 정리를 다음으로 미룹니다', err);
      }
    },
  };
}

/**
 * 연결하지 못한 까닭을 사용자가 할 일로 바꿔 말합니다.
 *
 * 주소를 고쳐야 하는 것과 기다렸다 다시 누르면 되는 것은 할 일이 정반대입니다.
 */
export function explainFailure(err: unknown, online: boolean): string {
  const { kind, message } = (err ?? {}) as { kind?: string; message?: string };
  if (typeof message !== 'string') return typeof err === 'string' ? err : '캘린더를 연결하지 못했습니다.';
  if (kind === 'address') return `주소를 확인해 주세요. ${message}`;
  if (kind === 'temporary') {
    const why = online ? message : '인터넷에 연결되어 있지 않습니다. 연결한 뒤 다시 시도해 주세요.';
    return `지금은 연결할 수 없습니다. ${why} 입력한 주소는 저장하지 않았고 입력칸에 그대로 있습니다.`;
  }
  return message;
}
