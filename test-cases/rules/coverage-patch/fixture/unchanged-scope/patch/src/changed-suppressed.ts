export function compute(value: number): number {
  const doubled = value * 2;
  // no-mistakes-disable-next-line coverage-patch
  return doubled > 0 ? doubled : 0;
}
