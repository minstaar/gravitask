import type { Repeat } from './repeat';

/** 할 일과 구독 일정의 각 회차를 마감 시각 하나로 표시합니다. */

export interface Task {
  id: string;
  title: string;
  /** 마감 시각 (epoch ms) */
  due: number;

  /**
   * 반복 규칙. 없으면 한 번 하고 끝나는 일입니다.
   *
   * 회차를 미리 만들어 두지 않습니다. 이 할 일 한 줄이 계열 전체이고, 완료할
   * 때마다 due가 다음 회차로 굴러갑니다 — 자세한 사정은 repeat.ts에 있습니다.
   * 그래서 화면의 카드 한 장은 언제나 '다음 회차'입니다.
   */
  repeat?: Repeat;
  categoryId: string;
  /** 생성 시각 (epoch ms). 연소 막대 등 '전체 대비 남은 비율' 계산에 씀 */
  createdAt: number;
  /** 완료 시각 (epoch ms). null이면 미완료 */
  completedAt: number | null;

  /**
   * 어느 소스에서 왔는지. 없으면 우리가 소유한 로컬 항목입니다.
   *
   * 완료를 처리하는 방법이 소스마다 다르기 때문에 필요합니다 — 우리 것은
   * 기록으로 옮기고, 남의 것은 옮길 수 없으니 표시만 남깁니다.
   */
  sourceId?: string;

  /**
   * 반복 일정에서 이 회차를 가리키는 키.
   *
   * ICS의 UID는 일정 하나가 아니라 반복 계열 전체에 붙습니다. 매주 월요일
   * 수업 열두 번이 전부 같은 UID를 씁니다. 그래서 UID만으로 완료를 표시하면
   * 이번 주 수업을 체크하는 순간 학기 전체가 완료 처리됩니다.
   */
  occurrenceKey?: string;
}

export type NewTask = Omit<Task, 'id' | 'createdAt' | 'completedAt'>;

/**
 * 완료 기록.
 *
 * 완료한 할 일은 버리지 않고 별도 파일로 옮깁니다. 살아 있는 목록에 계속
 * 쌓아두면 체크 한 번의 저장 비용이 지난 이력 전체에 비례하고, 그 쓰기가
 * 깨졌을 때 잃는 것도 이력 전체입니다.
 *
 * 주제 이름은 완료 시점의 값을 복사해 둡니다. 기록은 그때 무슨 일이 있었는지
 * 말해야 하는데, 주제를 지우거나 이름을 바꿨다고 지난 기록의 의미가 바뀌면
 * 기록이 아닙니다. 이름을 잡아둘 수 있는 순간은 완료하는 그때뿐입니다.
 */
export interface ArchivedTask extends Task {
  completedAt: number;
  categoryName: string;
}

/**
 * 주제에는 색이 없습니다.
 *
 * 카드 색은 긴급도를 나타내고, 주제는 열의 이름과 위치로 구분합니다.
 */
export interface Category {
  id: string;
  name: string;
  order: number;
}

/**
 * 로컬 할 일과 구독 일정이 화면에 제공하는 공통 인터페이스입니다.
 * 편집할 수 있는 소스만 쓰기 메서드를 구현합니다.
 */
export interface TaskSource {
  readonly id: string;
  readonly kind: 'local' | 'ics';
  readonly label: string;
  /**
   * 항목 자체를 고치거나 지울 수 있는가 — 제목·마감 수정, 삭제.
   *
   * 소유 여부이기도 합니다. 우리가 소유한 소스에서만 완료를 '옮기기'로
   * 처리할 수 있습니다.
   */
  readonly writable: boolean;

  /**
   * 완료 표시를 할 수 있는가.
   *
   * writable과 다릅니다. 남의 캘린더는 고칠 수 없지만 "이건 처리했다"는 표시는
   * 할 수 있어야 합니다 — 오히려 그게 이 위젯에서 가장 자주 하는 일입니다.
   * 예전에는 둘을 한 값으로 묶어 두어서, 읽기 전용 소스를 붙이는 순간 체크
   * 자체가 불가능해지는 구조였습니다.
   */
  readonly completable: boolean;

  list(): Promise<Task[]>;
  /** 소스 내용이 바뀌면 호출됨. 해제 함수를 반환 */
  subscribe(onChange: () => void): () => void;

  add?(input: NewTask): Promise<Task>;
  update?(id: string, patch: Partial<Omit<Task, 'id'>>): Promise<void>;
  remove?(id: string): Promise<void>;

  /**
   * 이미 신원이 있는 할 일을 도로 넣습니다.
   *
   * add와 다릅니다 — add는 새 id를 발급하지만 insert는 원래 id를 지킵니다.
   * 되돌리기가 id를 바꿔 버리면 되돌리기 스택이 가리키던 항목을 잃습니다.
   */
  insert?(task: Task): Promise<void>;
}
