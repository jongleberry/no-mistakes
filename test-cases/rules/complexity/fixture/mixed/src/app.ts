export function simple(x: number): number {
  return x > 0 ? x : 0;
}

export function branchy(a: boolean, b: boolean, c: boolean, d: boolean): number {
  if (a && b) {
    return c || d ? 1 : 2;
  }
  return 0;
}

export function withNestedCallback(items: number[], flag: boolean): number[] {
  if (!flag) {
    return [];
  }
  return items.filter((item) => item > 0 && item < 10);
}

// no-mistakes-disable-next-line complexity
export function suppressedTs(a: boolean, b: boolean, c: boolean, d: boolean): boolean {
  return a && b && c && d;
}
