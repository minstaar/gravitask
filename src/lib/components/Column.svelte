<script lang="ts" module>
  /**
   * 한 화면의 주제 수가 바뀔 때 폭이 따라가는 시간.
   *
   * 양옆 손잡이를 끌면 폭이 레인 하나씩 바뀝니다. 그대로 두면 한 칸마다
   * 뚝 끊겨 붙어서 끄는 손과 따로 놉니다. 레인 폭·내용 폭을 이 시간 동안
   * 미끄러뜨리고 새로 들어오는 레인은 같은 시간에 서서히 나타나게 합니다.
   * App이 창을 이만큼 붙잡아 두므로 값은 여기 한 곳에 둡니다.
   */
  export const WIDTH_MS = 200;
  // 곡선은 빠르게 출발해 천천히 멈춥니다. 끄는 동안 한 칸씩 연달아 바뀌면
  // 전환이 매번 새로 시작되는데, 느리게 출발하는 ease는 그때마다 멈칫해서
  // 버벅이는 것처럼 보입니다.
</script>

<script lang="ts">
  import { theme } from '../theme';
  import { computeAxis, laneMetrics } from '../layout';
  import type { Category, Task } from '../types';
  import { hoursUntil, type Zone } from '../urgency';
  import TaskCard from './TaskCard.svelte';
  import { fade } from 'svelte/transition';
  import { untrack } from 'svelte';

  let {
    tasks,
    categories,
    now,
    reducedMotion = false,
    budget,
    zoom = 1,
    perPage = 4,
    settleDelay = 0,
    heldId = null,
    pageWanted,
    onTurn,
    onToggle,
    onMenu,
  }: {
    tasks: Task[];
    categories: Category[];
    now: number;
    reducedMotion?: boolean;
    /** 한 번에 보여줄 주제 수 */
    perPage?: number;
    /** 기둥이 쓸 수 있는 최대 높이(px). 화면 크기에서 옵니다 */
    budget?: number;
    /** 배율. 끄는 거리를 화면 픽셀에서 CSS 픽셀로 되돌리는 데 씁니다 */
    zoom?: number;
    /** 카드가 빠지는 동안 남은 카드들이 기다릴 시간(ms) */
    settleDelay?: number;
    /** 지금 고치는 중인 카드의 id. 그 카드만 표시가 붙고 완료가 막힙니다 */
    heldId?: string | null;
    /** 보려는 쪽. 주제가 줄어 없어졌으면 마지막 쪽을 보여 줍니다 */
    pageWanted: number;
    /** 쪽마다 폭이 달라 창도 함께 움직여야 하므로, 넘기는 일은 창을 쥔 쪽이 합니다 */
    onTurn: (page: number) => void;
    onToggle: (t: Task) => void;
    onMenu: (t: Task, x: number, y: number) => void;
  } = $props();

  const L = theme.layout;

  /**
   * 주제가 많으면 페이지로 나눕니다.
   *
   * 주제 수만큼 옆으로 자라게 두면 위젯이 화면을 다 차지합니다. 레인 폭은
   * 그대로 두고 레인 수를 붙듭니다.
   *
   * 대신 안 보이는 주제의 급한 일까지 같이 숨으면 위젯이 본업을 잃습니다.
   * 그래서 페이지 표시에 점을 찍어, 저쪽에 24시간 안에 마감되는 일이 있다는
   * 사실만은 넘겨보지 않아도 알 수 있게 합니다.
   */
  const pages = $derived.by(() => {
    const size = Math.max(1, Math.min(perPage, categories.length || 1));
    const out: Category[][] = [];
    for (let i = 0; i < categories.length; i += size) out.push(categories.slice(i, i + size));
    return out.length > 0 ? out : [[]];
  });

  const page = $derived(Math.min(pageWanted, pages.length - 1));
  const visible = $derived(pages[page] ?? []);

  /**
   * 그 페이지에 24시간 안에 마감되는 일이 있는가.
   *
   * 이미 지난 일은 세지 않습니다. 예전에는 셌는데, 몇 주 전에 놓친 일 하나가
   * 그 페이지에 점을 영영 켜 두었습니다. 늘 켜진 불은 아무것도 알리지 못합니다.
   * 지난 일은 그 페이지를 열면 마감선 아래에서 보이고, 점은 '지금 넘겨 봐야
   * 할 이유'만 맡습니다.
   */
  const urgentPages = $derived(
    pages.map((group) => {
      const ids = new Set(group.map((c) => c.id));
      return tasks.some((t) => {
        if (t.completedAt !== null || !ids.has(t.categoryId)) return false;
        const h = hoursUntil(t.due, now);
        return h >= 0 && h <= L.runwayHours;
      });
    })
  );

  const axis = $derived(computeAxis(tasks, visible, now, { reducedMotion, budget }));

  /**
   * 주제 수가 막 바뀌었는가. 그동안은 위젯 상자 밖을 잘라 냅니다.
   *
   * 새 레인은 기존 레인들 바로 뒤에 놓이고, 기존 레인들은 그 200ms 동안
   * 좁아집니다. 그래서 새 레인이 오른쪽에서 끌려 들어오는데, 상자는 아직
   * 덜 넓어져서 그대로 두면 상자 바깥 바탕화면 위로 카드가 보입니다.
   * 바깥을 자르면 같은 움직임이 상자 가장자리에서 나오는 것으로 보입니다.
   *
   * 전환 동안에만 자릅니다. 평소에도 자르면 가장자리 카드의 그림자나
   * 펼친 카드가 함께 잘립니다.
   */
  let resizing = $state(false);
  let lastCount: number | null = null;

  $effect.pre(() => {
    const n = visible.length;
    return untrack(() => {
      const changed = lastCount !== null && lastCount !== n;
      lastCount = n;
      if (!changed || reducedMotion) return;
      resizing = true;
      const timer = setTimeout(() => (resizing = false), WIDTH_MS + 40);
      return () => clearTimeout(timer);
    });
  });

  /**
   * 새로 들어오는 주제 이름의 나타남.
   *
   * 레인 자체에는 걸지 않습니다. 레인에는 잘린 구역·카드 그림자·숨 쉬는
   * 빛 층이 들어 있어서, 통째로 투명도를 바꾸면 매 프레임 레인 전체를 따로
   * 그려 합쳐야 하고 그게 바탕화면 위젯에서 버벅임으로 보였습니다. 레인은
   * 상자 가장자리가 잘라 주므로 서서히 나타날 필요가 없습니다.
   */
  const laneIn = $derived({ duration: reducedMotion ? 0 : WIDTH_MS });


  /**
   * 레인 폭은 주제가 늘면 줄고, 줄면 늘어납니다.
   *
   * 선호 폭을 고정해두면 주제 수에 폭이 선형으로 붙어 학기 중 6과목이면
   * 화면 절반을 먹습니다. 반대로 상한만 두면 주제가 하나일 때 기둥이
   * 입력줄보다 좁아집니다. 양쪽을 다 붙드는 계산은 layout에 있습니다.
   */
  const metrics = $derived(laneMetrics(visible.length));
  const laneW = $derived(metrics.laneW);
  const width = $derived(metrics.width);

  /**
   * 호버로 펼칠 방향과 한도.
   *
   * 카드는 늘 오른쪽으로 펼쳐졌습니다. 그런데 맨 오른쪽 레인은 오른쪽에 남은
   * 자리가 레인 폭뿐이라, 조금이라도 펼쳐지면 그만큼이 창 밖으로 나갑니다.
   * 창은 패널 크기에 맞춰 잡히므로 삐져나간 부분은 그대로 잘립니다.
   *
   * 마감 시각을 붙이면서 눈에 띄었을 뿐, 긴 제목에서는 원래 있던 문제입니다.
   *
   * 넓은 쪽으로 펼치고, 그 쪽에 남은 만큼으로 한도를 겁니다. 왼쪽 여백은
   * 축 표기(12h·DUE)의 자리라 거기까지는 넘어가지 않습니다.
   */
  const laneOffset = (i: number) => i * (laneW + L.laneGap);

  /** 화면에는 안 적지만 읽어 주기는 해야 하는 구역 이름 */
  const zoneLabel = (zone: string) =>
    zone === 'overdue' ? '기한 지남' : zone === 'runway' ? '24시간 이내' : '예정';
  const roomRight = (i: number) => width - L.gutter - laneOffset(i);
  /**
   * 왼쪽으로는 눈금 여백까지 갈 수 있습니다.
   *
   * 예전에는 레인들이 시작하는 자리에서 멈췄습니다. 옆 레인이 있을 때는
   * 어차피 남는 폭이 넉넉해서 티가 안 났는데, 주제가 하나면 이 값이 곧
   * 레인 폭이라 카드가 한 뼘도 못 펼쳐집니다.
   *
   * 눈금 여백은 축 표기(12h·DUE)의 자리입니다. 펼치는 동안만 그 위를 덮는데,
   * 제목이 레인보다 길어서 펼치는 순간에는 잘린 제목을 읽는 쪽이 급합니다.
   * 그리고 카드 폭에는 CSS 쪽에 300px 상한이 따로 있어, 이 여유가 실제로
   * 쓰이는 건 그 사이에 걸린 제목뿐입니다.
   */
  const roomLeft = (i: number) => laneOffset(i) + laneW + L.gutter;
  const flipOf = (i: number) => roomRight(i) < roomLeft(i);
  const roomOf = (i: number) => Math.max(roomRight(i), roomLeft(i));

  /**
   * 구역을 끌어 본 거리.
   *
   * 지남과 대기는 레인마다 따로입니다 — 높이가 순서(몇 번째)를 뜻할 뿐이라
   * 레인끼리 맞춰 둘 이유가 없습니다.
   *
   * 활주로는 하나를 모든 레인이 같이 씁니다. 여기서 높이는 순서가 아니라
   * 실제 시각이라, 레인마다 따로 밀면 "같은 높이 = 같은 시간"이 깨져 이 위젯의
   * 전제가 무너집니다. 같이 밀면 보이는 시간 창이 옮겨질 뿐 비교는 그대로입니다.
   */
  const RUNWAY = 'runway';
  let pan = $state<Record<string, number>>({});

  const keyOf = (laneId: string, zone: Zone) => (zone === 'runway' ? RUNWAY : `${laneId}|${zone}`);

  const viewportOf = (zone: Zone) =>
    zone === 'overdue' ? axis.overdueHeight : zone === 'runway' ? axis.runwayHeight : axis.queueHeight;

  const contentOf = (laneIndex: number, zone: Zone) =>
    zone === 'overdue'
      ? axis.lanes[laneIndex].content.overdue
      : zone === 'runway'
        ? axis.runwayContent
        : axis.lanes[laneIndex].content.queue;

  const rangeOf = (laneIndex: number, zone: Zone) =>
    Math.max(0, contentOf(laneIndex, zone) - viewportOf(zone));

  /**
   * 손대지 않았을 때 어디를 보여줄지.
   *
   * 활주로와 대기는 아래가 급한 쪽입니다(마감이 이를수록 아래). 그래서 0에서
   * 시작하면 가장 급한 것이 보입니다.
   *
   * 지남은 반대입니다. 오래 밀린 것일수록 깊이 가라앉으므로 아래쪽이 가장 오래된
   * 것이고, 방금 놓쳐서 아직 손쓸 만한 것은 마감선 바로 아래 — 즉 위쪽에 있습니다.
   * 0에서 시작하면 지난주에 놓친 것들만 보이고 오늘 놓친 것은 화면 밖으로
   * 나갑니다. 그래서 지남만 끝까지 올려서 시작합니다.
   */
  const restingPan = (zone: Zone, range: number) => (zone === 'overdue' ? range : 0);

  const panOf = (laneId: string, laneIndex: number, zone: Zone) => {
    const range = rangeOf(laneIndex, zone);
    const set = pan[keyOf(laneId, zone)];
    return set === undefined ? restingPan(zone, range) : Math.min(set, range);
  };

  /**
   * 할 일이 줄면 끌 수 있는 범위도 줄어듭니다. 그대로 두면 빈 곳을 보고 있게
   * 되므로 범위 안으로 되돌립니다.
   */
  $effect(() => {
    const next: Record<string, number> = {};
    let changed = false;
    for (const [k, v] of Object.entries(pan)) {
      let limit = 0;
      if (k === RUNWAY) limit = Math.max(0, axis.runwayContent - axis.runwayHeight);
      else {
        const [laneId, zone] = k.split('|') as [string, Zone];
        const i = visible.findIndex((c) => c.id === laneId);
        if (i < 0) {
          // 다른 페이지의 주제는 지금 잴 수 없습니다. 버리지 않고 그대로 둡니다 —
          // 페이지를 돌아왔을 때 밀어둔 자리가 남아 있어야 합니다.
          next[k] = v;
          continue;
        }
        limit = rangeOf(i, zone);
      }
      const clamped = Math.min(v, limit);
      if (clamped > 0) next[k] = clamped;
      if (clamped !== v) changed = true;
    }
    if (changed) pan = next;
  });

  /** 활주로는 offset이 하나뿐이라 가장자리 그늘도 레인마다가 아니라 한 번만 그립니다 */
  const runwayRange = $derived(Math.max(0, axis.runwayContent - axis.runwayHeight));
  const runwayPan = $derived(Math.min(pan[RUNWAY] ?? 0, runwayRange));

  /**
   * 손이 올라온 카드를 구역 안으로 끌어들입니다.
   *
   * 구역은 창이라서 끌어 놓은 자리에 따라 카드가 위나 아래로 반쯤 잘립니다.
   * 가만히 있을 때는 그게 맞습니다 — 창 밖은 안 보이는 게 창의 뜻입니다.
   * 그런데 읽으려고 손을 올린 카드까지 반만 보이면 창이 아니라 고장입니다.
   *
   * clip-path로는 한 장만 빼줄 수 없습니다. 그래서 자르는 쪽이 아니라 카드
   * 쪽을 옮깁니다 — 잘린 만큼만 밀어 넣으면 전부 보입니다.
   *
   * 커서를 놓칠 걱정은 없습니다. 카드는 잘려 나간 쪽의 반대로만, 잘린 만큼만
   * 움직입니다. 커서는 보이던 부분 위에 있었고 그 부분은 움직인 뒤에도
   * 카드 안이라, 손이 미끄러져 원위치로 튕기는 일이 생기지 않습니다.
   *
   * 활주로에서도 같이 합니다. 높이가 곧 시각인 구역이라 옮기는 것이 마음에
   * 걸리지만, 손을 올린 동안만이고 떼면 스프링이 제 시각으로 되돌립니다.
   * 잠깐 어긋나는 것과 아예 못 읽는 것 중에서는 앞이 낫습니다.
   */
  let hoverId = $state<string | null>(null);

  const pulledInto = (y: number, laneId: string, laneIndex: number, zone: Zone) => {
    const offset = panOf(laneId, laneIndex, zone);
    const lo = offset;
    const hi = offset + viewportOf(zone) - L.cardHeight;
    // 구역이 카드 한 장보다 낮으면 어디에 둬도 잘립니다. 그때는 손대지 않습니다.
    if (hi < lo) return y;
    return Math.max(lo, Math.min(hi, y));
  };

  /* ---------- 끌기 ---------- */

  let dragging = $state<string | null>(null);

  /**
   * 4px은 움직여야 끄는 것으로 봅니다.
   *
   * 카드마다 완료 버튼이 있어서, 누르는 손이 조금 흔들렸다고 화면이 밀리면
   * 체크가 불안해집니다. 반대로 정말 끌었다면 그 끝의 클릭은 삼켜야 합니다 —
   * 손을 떼는 위치에 있던 카드가 완료되면 그게 더 나쁩니다.
   */
  const DRAG_THRESHOLD = 4;

  function startPan(e: PointerEvent, laneId: string, laneIndex: number, zone: Zone) {
    if (e.button !== 0) return;
    const limit = rangeOf(laneIndex, zone);
    if (limit <= 0) return;

    const key = keyOf(laneId, zone);
    const startY = e.clientY;
    // 아직 손대지 않았으면 지금 보고 있는 자리에서 이어서 끌어야 합니다
    const startPan = panOf(laneId, laneIndex, zone);
    let moved = false;

    const onMove = (ev: PointerEvent) => {
      // clientY는 배율이 곱해진 화면 픽셀인데 pan은 배율 안쪽의 CSS 픽셀입니다
      const delta = (ev.clientY - startY) / (zoom || 1);
      if (!moved && Math.abs(delta) < DRAG_THRESHOLD) return;
      moved = true;
      dragging = key;
      pan = { ...pan, [key]: Math.max(0, Math.min(limit, startPan + delta)) };
    };

    const onUp = () => {
      window.removeEventListener('pointermove', onMove);
      window.removeEventListener('pointerup', onUp);
      dragging = null;
      if (moved) {
        window.addEventListener('click', (ev) => ev.stopPropagation(), {
          capture: true,
          once: true,
        });
      }
    };

    window.addEventListener('pointermove', onMove);
    window.addEventListener('pointerup', onUp);
  }

  function wheelPan(e: WheelEvent, laneId: string, laneIndex: number, zone: Zone) {
    if (e.ctrlKey || e.metaKey) return; // 배율 조작이라 여기서 가로채면 안 됩니다
    const limit = rangeOf(laneIndex, zone);
    if (limit <= 0) return;
    e.preventDefault();
    const key = keyOf(laneId, zone);
    const from = panOf(laneId, laneIndex, zone);
    pan = { ...pan, [key]: Math.max(0, Math.min(limit, from - e.deltaY)) };
  }

  /* ---------- 눈금 ---------- */

  /**
   * 눈금은 활주로를 끈 만큼 같이 움직입니다.
   *
   * 눈금이 제자리에 남으면 카드와 어긋나 거짓말을 하게 됩니다. 창 밖으로 나간
   * 눈금은 그리지 않습니다.
   */
  const ticks = $derived.by(() => {
    if (axis.runwayContent <= L.runwayCollapsed) return [];
    const offset = pan[RUNWAY] ?? 0;
    return L.runwayTicks
      .map((f) => {
        const h = L.runwayHours * f;
        const local = axis.runwayFloor + f * axis.runwayTravel + L.cardHeight / 2 - offset;
        return { label: `${Math.round(h)}h`, y: axis.deadlineY + local, local };
      })
      .filter((t) => t.local > 6 && t.local < axis.runwayHeight - 6);
  });

  const zones: Zone[] = ['overdue', 'runway', 'queue'];
  const bottomOf = (zone: Zone) =>
    zone === 'overdue' ? 0 : zone === 'runway' ? axis.deadlineY : axis.boundaryY;
</script>

<!--
  시간축 하나를 모든 주제가 공유하고, 주제마다 레인을 하나씩 가집니다.

  뼈대(마감선·경계선·활주로 띠·눈금)는 한 번만 그립니다. 주제마다 축을 통째로
  복제하면 공간이 주제 수에 비례해 늘고, 축이 다르면 높이의 의미도 달라져
  주제를 가로지르는 비교가 불가능해집니다.
-->
<section
  class="widget"
  class:resizing
  style:--surface={theme.surface.background}
  style:--surface-border={theme.surface.border}
  style:--text={theme.surface.text}
  style:--text-muted={theme.surface.textMuted}
  style:--axis={theme.surface.axis}
  style:--boundary={theme.surface.boundary}
  style:--deadline={theme.surface.deadline}
  style:--fs-title="{theme.type.title}px"
  style:--fs-due="{theme.type.due}px"
  style:--fs-meta="{theme.type.meta}px"
  style:--fs-axis="{theme.type.axis}px"
  style:--gutter="{L.gutter}px"
  style:--lane-w="{laneW}px"
  style:--lane-gap="{L.laneGap}px"
  style:--content-w="{width}px"
  style:--width-ms="{reducedMotion ? 0 : WIDTH_MS}ms"
  style:--width-ease="cubic-bezier(0.2, 0.8, 0.2, 1)"
>
  <!--
    쪽 번호를 직접 누릅니다. 화살표로 한 칸씩 넘기게 하면 3쪽으로 가는 데 두 번
    눌러야 하고, 무엇보다 과녁이 너무 작습니다.
  -->
  {#if pages.length > 1}
    <div class="pager" style:width="{width}px">
      {#each pages as group, i (i)}
        <button
          class="page"
          class:on={i === page}
          class:urgent={urgentPages[i] && i !== page}
          aria-current={i === page ? 'page' : undefined}
          title={group.map((c) => c.name).join(', ')}
          onclick={() => onTurn(i)}
        >
          {i + 1}
        </button>
      {/each}
    </div>
  {/if}

  <header style:padding-left="{L.gutter}px">
    {#each axis.lanes as lane (lane.category.id)}
      <span class="lane-name" in:fade={laneIn}>
        {lane.category.name}
        {#if lane.upcoming > 0}<em title="남은 할 일">{lane.upcoming}</em>{/if}
      </span>
    {/each}
  </header>

  <div class="column" style:height="{axis.height}px">
    <!-- 활주로 바닥 틴트. 비어 있어도 남겨둡니다 — 빈 활주로는 "오늘은 급한 게 없다"는 정보입니다 -->
    <div class="runway" style:bottom="{axis.deadlineY}px" style:height="{axis.runwayHeight}px"></div>
    <div class="axis-line"></div>

    <!--
      축 표기는 전부 왼쪽 여백에 모읍니다.
      12h 눈금과 DUE·24H는 다 같은 종류 — 높이가 무슨 시각인지 말하는 값입니다.
      한데 모으면 왼쪽은 축, 오른쪽은 내용으로 갈려서 읽기 쉽고, 라벨이 카드와
      겹칠 일도 사라집니다.
    -->
    {#each ticks as tick (tick.label)}
      <span class="tick" style:bottom="{tick.y}px">{tick.label}</span>
    {/each}

    <!-- 시간 단위는 소문자로 통일합니다. DUE만 대문자인데, 그건 단위가 아니라 단어입니다 -->
    <span class="tick edge" style:bottom="{axis.boundaryY}px">{L.runwayHours}h</span>
    <span class="tick edge due" style:bottom="{axis.deadlineY}px">DUE</span>

    <div class="boundary" style:bottom="{axis.boundaryY}px"></div>

    <!-- 레인. 뼈대를 공유하므로 같은 높이는 모든 레인에서 같은 뜻입니다 -->
    <div class="lanes">
      {#each axis.lanes as lane, li (lane.category.id)}
        <div class="lane">
          {#each zones as zone (zone)}
            {@const range = rangeOf(li, zone)}
            {@const offset = panOf(lane.category.id, li, zone)}
            {@const height = viewportOf(zone)}
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div
              class="zone"
              class:pannable={range > 0}
              class:dragging={dragging === keyOf(lane.category.id, zone)}
              style:bottom="{bottomOf(zone)}px"
              style:height="{height}px"
              onpointerdown={(e) => startPan(e, lane.category.id, li, zone)}
              onwheel={(e) => wheelPan(e, lane.category.id, li, zone)}
            >
              <!-- 카드가 우클릭을 받으므로 역할이 필요합니다. 한 구역은 그
                   구역에 속한 할 일들의 목록이고, 카드 하나가 그 항목입니다. -->
              <div
                class="zone-content"
                role="list"
                aria-label="{lane.category.name} {zoneLabel(zone)}"
                style:transform="translateY({offset}px)"
              >
                {#each lane.placed.filter((p) => p.zone === zone) as p (p.task.id)}
                  <TaskCard
                    task={p.task}
                    visual={p.visual}
                    targetY={p.task.id === hoverId
                      ? pulledInto(p.y, lane.category.id, li, zone)
                      : p.y}
                    remaining={p.remaining}
                    deadline={p.deadline}
                    flip={flipOf(li)}
                    room={roomOf(li)}
                    {reducedMotion}
                    {settleDelay}
                    held={p.task.id === heldId}
                    onHover={(id) => (hoverId = id)}
                    {onToggle}
                    {onMenu}
                  />
                {/each}
              </div>

              <!-- 가장자리 그늘. 스크롤바 없이 "더 있다"를 알리는 유일한 신호입니다.
                   활주로는 offset을 모든 레인이 공유하므로 여기서 그리지 않습니다 —
                   레인마다 그리면 레인 폭만큼 끊긴 띠가 7개 생기고, 그 사이 틈이
                   주제를 가르는 선처럼 보입니다. -->
              {#if zone !== 'runway'}
                {#if offset > 0.5}<div class="fade down"></div>{/if}
                {#if offset < range - 0.5}<div class="fade up"></div>{/if}
              {/if}
            </div>
          {/each}
        </div>
      {/each}
    </div>

    <!-- 활주로의 가장자리 그늘. 레인을 가로질러 한 번만 그립니다 -->
    {#if runwayPan > 0.5}
      <div class="fade down wide" style:bottom="{axis.deadlineY}px"></div>
    {/if}
    {#if runwayPan < runwayRange - 0.5}
      <div class="fade up wide" style:bottom="{axis.boundaryY - 16}px"></div>
    {/if}

    <!-- 마감선. 지난 항목이 있으면 그 위로 올라갑니다 -->
    <div class="deadline" style:bottom="{axis.deadlineY}px"></div>
  </div>
</section>

<style>
  /**
   * 표면은 어두운 스크림입니다. 투명 창에서는 backdrop-filter가 흐릴 대상이
   * 없으므로(창 뒤 바탕화면은 페이지 밖입니다) 블러에 가독성을 기대면 안 됩니다.
   * 흰 배경화면 위 최악의 경우에도 본문 6.6:1, 보조 텍스트 4.6:1이 나옵니다.
   */
  /* 폭은 내용(header·column)에만 주고 바깥은 감쌉니다. .widget에 직접 주면
     border-box라 패딩과 테두리가 그 안에 포함돼 레인이 삐져나갑니다. */
  .widget {
    /* 활주로 배경과 선들이 이 값만큼 밖으로 나가야 상자 끝까지 닿습니다.
       숫자를 두 곳에 적으면 언젠가 한쪽만 고치게 되므로 값으로 뺍니다. */
    --widget-pad-x: 14px;
    border-radius: 14px;
    padding: 12px var(--widget-pad-x) 12px;
    background: var(--surface);
    border: 1px solid var(--surface-border);
    /* 창 여백(App의 PAD 12px) 안에서 끝나야 합니다. 더 번지면 창 끝에서 네모나게
       잘려, 밝은 배경화면에서 위젯 둘레의 테두리로 보입니다. 여백은 배율과 상관없이
       그대로라 그림자도 배율로 나눕니다. */
    box-shadow: 0 calc(2px / var(--z, 1)) calc(10px / var(--z, 1)) rgba(0, 0, 0, 0.36);
    color: var(--text);
    flex: none;
    width: max-content;
  }

  /* 패딩 상자 가장자리에서 자릅니다. 세로는 그대로 둡니다. */
  .widget.resizing {
    overflow-x: clip;
  }

  header {
    display: flex;
    gap: var(--lane-gap);
    margin-bottom: 10px;
    width: var(--content-w);
    transition: width var(--width-ms) var(--width-ease);
  }

  .pager {
    transition: width var(--width-ms) var(--width-ease);
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 4px;
    margin-bottom: 8px;
  }

  .page {
    position: relative;
    font-family: 'Cascadia Code', Consolas, ui-monospace, monospace;
    font-size: var(--fs-meta);
    font-variant-numeric: tabular-nums;
    line-height: 1;
    color: var(--text-muted);
    background: rgba(255, 255, 255, 0.06);
    border: 1px solid rgba(255, 255, 255, 0.14);
    border-radius: 6px;
    min-width: 26px;
    height: 26px;
    padding: 0 5px;
    cursor: pointer;
  }

  .page:hover {
    color: var(--text);
    background: rgba(255, 255, 255, 0.14);
  }

  .page.on {
    color: var(--text);
    background: rgba(90, 80, 190, 0.32);
    border-color: rgba(160, 150, 255, 0.5);
    cursor: default;
  }

  /**
   * 안 보이는 쪽에 24시간 안에 마감되는 일이 있으면 번호 위에 불이 들어옵니다.
   *
   * 이게 없으면 페이지를 나눈 대가로 위젯이 본업을 잃습니다 — 흘끗 보고 아는
   * 물건인데 절반이 숨어 버리니까요. 무엇이 급한지까지는 말하지 않습니다.
   * 넘겨볼 이유가 있다는 것만 알리면 충분합니다.
   */
  .page.urgent::after {
    content: '';
    position: absolute;
    top: -2px;
    right: -2px;
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--deadline);
    box-shadow: 0 0 5px var(--deadline);
  }

  /* 주제에는 색을 쓰지 않습니다. 카드가 이미 긴급도 색을 쓰고 있어서
     색 체계가 둘이 되면 서로 부조화하고 신호가 흐려집니다. */
  .lane-name {
    width: var(--lane-w);
    transition: width var(--width-ms) var(--width-ease);
    flex: none;
    font-size: var(--fs-meta);
    font-weight: 650;
    letter-spacing: 0.02em;
    color: var(--text);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .lane-name em {
    font-style: normal;
    font-family: 'Cascadia Code', Consolas, ui-monospace, monospace;
    font-size: var(--fs-axis);
    color: var(--text-muted);
    margin-left: 5px;
  }

  .column {
    position: relative;
    width: var(--content-w);
    transition:
      height 0.25s ease,
      width var(--width-ms) var(--width-ease);
  }

  .lanes {
    position: absolute;
    inset: 0;
    left: var(--gutter);
    display: flex;
    gap: var(--lane-gap);
  }

  .lane {
    position: relative;
    width: var(--lane-w);
    transition: width var(--width-ms) var(--width-ease);
    flex: none;
  }

  /**
   * 펼친 카드가 옆 레인에 덮이지 않게 합니다.
   *
   * 아래 .zone의 clip-path는 세로만 자르려고 쓴 것인데, clip-path는 쌓임
   * 맥락을 함께 만듭니다. 그래서 카드에 z-index를 아무리 크게 줘도 그 값이
   * 레인 밖으로 나가지 못하고, 레인끼리는 DOM 순서대로 그려집니다 — 뒤
   * 레인이 앞 레인의 펼친 카드를 통째로 덮습니다.
   *
   * 맨 오른쪽 레인만 멀쩡해 보이던 이유가 이것입니다. 그 레인은 왼쪽으로
   * 펼치는데 자기가 마지막 순서라 덮을 것이 없었습니다.
   *
   * 카드가 아니라 레인을 올립니다. 카드의 z-index는 갇혀 있지만 레인은
   * 형제들과 같은 층에 있으니 여기서는 통합니다.
   */
  /* .card는 다른 컴포넌트가 그리므로 :global로 지목해야 합니다. 안 그러면
     Svelte가 쓰이지 않는 선택자로 보고 통째로 지워, 고친 것이 사라집니다. */
  /**
   * 경계선과 마감선은 카드 위에 그립니다(z-index 6). 그래야 대기 구역 첫
   * 카드가 점선을 덮어 선이 끊기지 않습니다.
   *
   * 그런데 그 때문에 고치는 중인 카드의 흰 테두리도 선에 가려집니다. 24시간
   * 경계나 마감선에 걸친 카드를 수정하면 테두리가 그 자리에서 사라져,
   * 무엇을 고치는 중인지 알려주는 유일한 표시가 끊깁니다.
   *
   * 붙잡힌 동안에는 레인을 선 위로 올립니다. 그 레인 폭만큼 점선이 끊기지만,
   * 그건 고치는 동안만이고 표시가 사라지는 것보다 훨씬 낫습니다.
   */
  .lane:has(:global(.card:hover)),
  .lane:has(:global(.card.held)) {
    z-index: 40;
  }

  /**
   * 구역은 저마다 창입니다. 안의 카드가 창보다 높으면 끌어서 봅니다.
   *
   * overflow:hidden 대신 clip-path를 쓰는 이유는 가로는 열어 두어야 하기
   * 때문입니다. 좁은 레인에서 잘린 제목을 호버로 펼쳐 보는 기능이 있는데,
   * overflow:hidden은 세로만 자를 방법이 없어 그 펼침까지 같이 잘라 버립니다.
   *
   * 양쪽을 다 엽니다. 오른쪽에 자리가 모자란 레인은 왼쪽으로 펼치는데,
   * 왼쪽이 막혀 있으면 그 펼침이 레인 경계에서 잘립니다.
   */
  .zone {
    position: absolute;
    left: 0;
    right: 0;
    clip-path: inset(0 -420px 0 -420px);
  }

  .zone.pannable {
    cursor: grab;
    touch-action: none;
  }

  .zone.dragging {
    cursor: grabbing;
  }

  .zone-content {
    position: absolute;
    inset: 0;
  }

  /* 스크롤바를 두지 않기로 했으므로 "더 있다"는 이 그늘로만 전해집니다.
     너무 옅으면 아무 말도 못 하고, 진하면 카드를 가립니다. */
  .fade {
    position: absolute;
    left: 0;
    right: 0;
    height: 16px;
    pointer-events: none;
    z-index: 5;
  }

  .fade.up {
    top: 0;
    background: linear-gradient(to bottom, rgba(10, 11, 16, 0.75), transparent);
  }

  .fade.down {
    bottom: 0;
    background: linear-gradient(to top, rgba(10, 11, 16, 0.75), transparent);
  }

  /* 활주로용. 레인을 가로질러 한 줄로 이어져야 주제 사이 틈이 선처럼 보이지 않습니다 */
  .fade.wide {
    left: calc(var(--gutter) - 10px);
    right: calc(-1 * var(--widget-pad-x));
    top: auto;
  }

  /**
   * 활주로 배경은 상자 오른쪽 끝까지 닿아야 합니다.
   *
   * 기둥 안에만 두면 상자 패딩 14px 앞에서 멈춥니다. 왼쪽은 축 라벨이 그
   * 빈자리를 설명하지만 오른쪽에는 아무것도 없어서, 붉은 띠가 그냥 잘린
   * 것처럼 보이고 그 옆의 어두운 띠가 눈에 걸립니다.
   *
   * 왼쪽 끝은 경계선·마감선과 같은 자리에서 시작합니다. 셋이 한 자리에서
   * 시작해야 활주로가 하나의 구역으로 읽힙니다.
   */
  .runway {
    position: absolute;
    left: calc(var(--gutter) - 10px);
    right: calc(-1 * var(--widget-pad-x));
    background: linear-gradient(to top, rgba(196, 43, 74, 0.1), rgba(196, 43, 74, 0.015));
  }

  .axis-line {
    position: absolute;
    left: var(--gutter);
    top: 0;
    bottom: 0;
    width: 1px;
    background: linear-gradient(to top, var(--axis), transparent);
    margin-left: -10px;
  }

  .tick {
    position: absolute;
    left: 0;
    width: calc(var(--gutter) - 16px);
    text-align: right;
    font-family: 'Cascadia Code', Consolas, ui-monospace, monospace;
    font-size: var(--fs-axis);
    color: var(--axis);
    transform: translateY(50%);
  }

  /**
   * DUE와 24H도 눈금입니다.
   *
   * 예전에는 오른쪽 끝에 붙어 있어서 맨 오른쪽 레인의 카드와 자리를 다퉜습니다.
   * 라벨을 옮기고 카드를 밀어내는 짓을 번갈아 하다가, 애초에 자리가 잘못이었다는
   * 걸 알았습니다 — 이 값들이 말하는 건 '높이가 무슨 시각인가'이고, 그건 왼쪽
   * 여백이 하는 일입니다. 옮기고 나니 겹칠 일 자체가 사라져서, 카드를 밀어내려고
   * 벌려 두었던 queueTop도 원래대로 돌렸습니다.
   */
  .tick.edge {
    letter-spacing: 0.08em;
    color: var(--text-muted);
  }

  .tick.due {
    color: var(--deadline);
  }

  /**
   * 경계선은 카드 위에 그립니다.
   *
   * 대기 구역 첫 카드가 이 선에 딱 붙어 있어서(queueTop = 0), 카드를 나중에
   * 그리면 카드가 점선을 덮어 레인 폭만큼 선이 끊깁니다. 선을 위로 올리면
   * 붙는 것과 선이 이어지는 것을 둘 다 얻습니다. 마감선도 같은 이유로
   * z-index를 씁니다.
   */
  .boundary {
    position: absolute;
    left: calc(var(--gutter) - 10px);
    right: calc(-1 * var(--widget-pad-x));
    border-top: 1px dashed var(--boundary);
    z-index: 6;
  }

  .deadline {
    position: absolute;
    left: calc(var(--gutter) - 10px);
    right: calc(-1 * var(--widget-pad-x));
    height: 1px;
    background: linear-gradient(90deg, var(--deadline), transparent);
    z-index: 6;
  }
</style>
