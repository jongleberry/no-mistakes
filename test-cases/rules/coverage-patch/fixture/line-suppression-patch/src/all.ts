export function g(x: number) {
  const a = x + 1; // no-mistakes-disable-line coverage-patch
  // no-mistakes-disable-next-line coverage-patch
  const b = x + 1;
  return a + b;
}
