export type Direction = 'asc' | 'desc';

export interface Paging {
  part: number;
  direction: Direction;
}

export interface One {
  page: number;
  sort: 'name' | 'created_at';
  label: string;
}

interface Later {
  page: number;
}
interface LaterType {
  page: number;
}
export { Later };
export type { LaterType };

export interface Base {
  sort: 'name' | 'created_at';
}
export interface Extended extends Base {
  page: number;
}

// Only pattern-types.ts and pattern-types-open.ts import these, each as the
// annotation of a destructured parameter and nowhere else.
export interface PatternInput {
  filter: { order: Direction };
}
export type PatternAlias = { filter: { order: Direction } };
export type PatternMember = 'asc' | 'desc';
export type PatternObject = { order: Direction };
export interface OpenPatternInput {
  filter: { order: string };
}
export type OpenPatternMember = string;
