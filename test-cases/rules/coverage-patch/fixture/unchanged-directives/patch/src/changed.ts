export function changedHelper(value: number): number {
  // no-mistakes-disable-next-line coverage-patch
  const covered = value * 2;
  // no-mistakes-disable-next-line coverage-patch
  return covered > 0 ? covered : 0;
}
