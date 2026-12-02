export function deletionOnly(value: number): number {
  const removed = value + 1;
  // no-mistakes-disable-next-line coverage-patch
  return value > 0 ? value : 0;
}
