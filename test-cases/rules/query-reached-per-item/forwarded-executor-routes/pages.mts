// no-mistakes-disable-file query-reached-per-item: keyset pagination within a single request
export async function pages(execute: (id: number) => Promise<{ id: number }[]>) {
  let cursor = 0;
  while (true) {
    const rows = await execute(cursor);
    if (rows.length < 100) break;
    cursor = rows.at(-1)!.id;
  }
}
