export const Note = () => <p>Don't</p>;
export function pick(open: boolean) { // no-mistakes-disable-line complexity: two states
  return open ? 1 : 2;
}
export function choose(open: boolean) {
  return open ? 3 : 4;
}
