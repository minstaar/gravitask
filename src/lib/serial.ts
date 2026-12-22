/**
 * 한 줄로 세웁니다.
 *
 * '읽어서 고쳐 쓰는' 일이 겹치면 나중에 쓴 쪽이 먼저 쓴 것을 지웁니다. 카드
 * 다섯 장을 빠르게 체크했을 때 기록에 한 장만 남은 것이 그 모양이었습니다.
 * 앞의 일이 실패해도 뒤의 일은 이어서 합니다.
 */
export function serial(): <T>(job: () => Promise<T>) => Promise<T> {
  let tail: Promise<unknown> = Promise.resolve();
  return (job) => {
    const run = tail.then(job, job);
    tail = run.catch(() => {});
    return run;
  };
}
