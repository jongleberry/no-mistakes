export function Empty() {
  return <p>You don't have any orders yet.</p>;
}

export function label(open: boolean) { // no-mistakes-disable-line complexity: two states
  return open ? "Open" : "Closed";
}

export function one() { // no-mistakes-disable-line complexity: no longer needed
  return 1;
}

// no-mistakes-disable-next-line complexty: misspelled
export function two() {
  return 2;
}

const example = "// no-mistakes-disable-line complexity: an example"; export const pick = (a: boolean) => (a ? 1 : 2);
export { example };
