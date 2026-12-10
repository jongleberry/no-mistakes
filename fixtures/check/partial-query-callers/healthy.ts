// no-mistakes-disable-file query-reached-per-item: stale exception
function increment(item: number) { return item + 1; }

export function run(items: number[]) {
  return items.map((item) => increment(item));
}
