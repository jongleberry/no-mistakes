import { withTx as run, begin } from "./db";
export function work(pool, args) {
  run(pool, ...args);
  run(...args);
  begin({}, ...args);
  run(pool, () => {}, ...args);
  begin({}, pool, ...args);
}
export function other(run, args) { run(...args); }
