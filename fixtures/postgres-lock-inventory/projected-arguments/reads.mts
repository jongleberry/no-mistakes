import { read } from "@example/db";
import sql from "sql-template-strings";
import { remote } from "./helper.mts";

function page(flag: boolean) {
  const tail = flag ? sql` FOR UPDATE` : sql``;
  const q = sql`SELECT * FROM bins`;
  q.append(tail);
  return { q };
}

function defaultPage(flag: boolean = false) {
  const tail = flag ? sql` FOR UPDATE` : sql``;
  const q = sql`SELECT * FROM stock`;
  q.append(tail);
  return { q };
}

export function list(unknown: boolean) {
  const { q } = page(false);
  read(q);
  const { q: locked } = page(true);
  read(locked);
  const { q: possible } = page(unknown);
  read(possible);
  const { q: plain } = defaultPage();
  read(plain);
  const { q: external } = remote(false);
  read(external);
  const { q: reserved } = remote(true);
  read(reserved);
}
