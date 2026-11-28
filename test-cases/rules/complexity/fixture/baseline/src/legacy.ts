export function grandfatheredOk(a: boolean, b: boolean, c: boolean, d: boolean): number {
  if (a && b && c && d) {
    return 1;
  }
  return 0;
}

export function grandfatheredExceeded(a: boolean, b: boolean, c: boolean, d: boolean): number {
  if (a && b) {
    return c || d ? 1 : 2;
  }
  return 0;
}

export function inlineAllowed(a: boolean, b: boolean, c: boolean, d: boolean): number {
  return a && b && c && d ? 1 : 0;
}

export function nowClean(x: number): number {
  return x > 0 ? x : 0;
}
