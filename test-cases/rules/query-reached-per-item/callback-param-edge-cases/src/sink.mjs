export function writeRow(row) {
  return row;
}
export function writeAudit(row) {
  return row;
}
export function safeNoop(_row) {}
export const api = {
  v1: {
    write: writeRow,
  },
};
export const mutableApi = {
  write: writeRow,
};
export const repo = {
  save: (row) => writeRow(row),
};
export const patchedRepo = {
  save: (row) => writeRow(row),
};
