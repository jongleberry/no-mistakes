/* no-mistakes-disable-next-line complexity: two states */
export function first(open: boolean) {
  return open ? 1 : 2;
}

export function second(open: boolean) { /* no-mistakes-disable-line complexity: two states */
  return open ? 1 : 2;
}

/* no-mistakes-disable-file complexity: a block cannot disable the file */
/** no-mistakes-disable-next-line complexity: documentation */
/*
 * Example:
 * no-mistakes-disable-next-line complexity: example
 */
export function third(open: boolean) {
  return open ? 1 : 2;
}

export const one = 1; // no-mistakes-disable-next-line complexity: shares the line
export function fourth(open: boolean) {
  return open ? 1 : 2;
}

/* no-mistakes-disable-next-line complexity: code follows */ export const two = 2;
export function fifth(open: boolean) {
  return open ? 1 : 2;
}
