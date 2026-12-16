// Imported twice by separate executors.
export function report() {
  return `SELECT DISTINCT id FROM orders`;
}
