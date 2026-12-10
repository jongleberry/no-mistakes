export function makeAdapter() {
  return {
    length: 1000,
    slice(start: number, _end: number) {
      return [start];
    },
  };
}

export const importedAdapter = makeAdapter();

export interface Array<T> {
  readonly length: number;
  slice(start: number, end: number): [T];
}

export type ReadonlyArray<T> = Array<T>;
