type Array<T> = { map(fn: (item: unknown) => unknown): unknown };
export function Masked(rows: Array<{ title: string }>) {
  return rows.map(row => <button>{row.title}</button>);
}
