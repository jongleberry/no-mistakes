import { read } from "@example/db";
type Page = { next?: string };
type Read = (query: { from?: string }) => Promise<Page>;
/** Each loop once with one function and once with a table. */
export async function pagesOne(maximum: number, run: Read) {
  let token: string | undefined;
  for (let attempt = 0; attempt < maximum; attempt++) {
    const page = await run({ from: token });
    token = page.next;
    if (!token) break;
  }
}
export async function pagesTable(maximum: number, table: Record<string, Read>, kind: string) {
  let token: string | undefined;
  for (let attempt = 0; attempt < maximum; attempt++) {
    const page = await table[kind]({ from: token });
    token = page.next;
    if (!token) break;
  }
}
export async function keysetOne(run: (sql: string, after: string) => Promise<{ id: string }[]>) {
  let after = "";
  while (true) {
    const rows = await run("select id from t where id > $1 order by id limit 100", after);
    if (rows.length === 0) break;
    after = rows[rows.length - 1].id;
  }
}
export async function keysetTable(table: Record<string, (sql: string, after: string) => Promise<{ id: string }[]>>, kind: string) {
  let after = "";
  while (true) {
    const rows = await table[kind]("select id from t where id > $1 order by id limit 100", after);
    if (rows.length === 0) break;
    after = rows[rows.length - 1].id;
  }
}
export async function callers(kind: string) {
  await pagesOne(5, read); // finding
  await pagesTable(5, { read }, kind); // finding
  await keysetOne(read); // finding
  await keysetTable({ read }, kind); // finding
}
