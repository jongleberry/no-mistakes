export function stillAnalyzed(a: boolean, b: boolean, c: boolean, d: boolean): number {
  if (a && b) {
    return c || d ? 1 : 2;
  }
  return 0;
}
