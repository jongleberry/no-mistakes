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
