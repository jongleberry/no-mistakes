export namespace Api {
  export const version = 1;
}

export function overloaded(x: string): string;
export function overloaded(x: number): number;
export function overloaded(x: string | number): string | number {
  return x;
}

export type Dual = { id: string };
export const Dual = { kind: "dual" };
