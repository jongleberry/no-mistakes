export const Note = () => <p>Don't</p>;
export function pick(open: boolean) { // no-mistakes-disable-line complexity: two states
  return open ? 1 : 2;
}
export function one() { // no-mistakes-disable-line complexity: no longer needed
  return 1;
}
// no-mistakes-disable-file complexity: too late
