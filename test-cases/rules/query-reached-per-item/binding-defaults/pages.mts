export async function pages(execute: (id: number) => Promise<{ id: number }[]>) {
  let cursor = 0;
  while (true) {
    // no-mistakes-disable-next-line query-reached-per-item: bounded keyset walk
    const rows = await execute(cursor);
    if (rows.length < 100) break;
    cursor = rows.at(-1)!.id;
  }
}
