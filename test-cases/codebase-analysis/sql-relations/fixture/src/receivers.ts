import { sql } from "@example/db";
import { shared } from "./shared";

export function declared() {
  const q = sql`SELECT * FROM a1`;
  q.append(" JOIN declared ON true");
}
export function reassigned() {
  let q = sql`SELECT * FROM a2`;
  q = q.append(" JOIN reassigned ON true");
}
export function branches(mine: boolean) {
  let query;
  if (mine) query = sql`SELECT * FROM items`;
  else query = sql`SELECT * FROM archived`;
  query.append(" JOIN branches ON true");
}
export function fromNull(on: boolean) {
  let query = null;
  if (on) query = sql`SELECT * FROM a3`;
  query.append(" JOIN from_null ON true");
}
export function nested() {
  let query;
  const fill = () => {
    query = sql`SELECT * FROM a4`;
  };
  fill();
  query.append(" JOIN nested_assign ON true");
}
export function logical(start: any) {
  let query = start;
  query ??= sql`SELECT * FROM a5`;
  query.append(" JOIN logical_assign ON true");
}
export function choice(on: boolean) {
  const query = on ? sql`SELECT * FROM a6` : null;
  query!.append(" JOIN choice ON true");
}
export function chained() {
  sql`SELECT * FROM a7`.append(" ").append(" JOIN chained ON true");
}
export function alias() {
  const first = sql`SELECT * FROM a8`;
  const second = first;
  second.append(" JOIN alias ON true");
}
export function computed() {
  const q = sql`SELECT * FROM a9`;
  q["append"](" JOIN computed ON true");
}
export function optional() {
  const q = sql`SELECT * FROM a10`;
  q?.append(" JOIN optional ON true");
}
export function unreadable(extra: string) {
  const q = sql`SELECT * FROM a11`;
  q.append(extra);
}
export function property() {
  const parts = { q: sql`SELECT * FROM a12` };
  parts.q.append(" JOIN property ON true");
}
export class Repo {
  query = sql`SELECT * FROM a13`;
  all() {
    this.query.append(" JOIN class_property ON true");
  }
}
export function element(list: any[]) {
  list[0].append(" JOIN element ON true");
}
export function parameter(query: Query) {
  query.append(" JOIN parameter ON true");
}
export function unassigned() {
  let query;
  query.append(" JOIN unassigned ON true");
}
export function helperResult() {
  const query = build();
  query.append(" JOIN helper_result ON true");
}
export function directCall() {
  build().append(" JOIN direct_call ON true");
}
export function destructured(parts: Parts) {
  const { query } = parts;
  query.append(" JOIN destructured ON true");
}
export function imported() {
  shared.append(" JOIN imported ON true");
}
export async function awaited() {
  (await build()).append(" JOIN awaited ON true");
}
export function raw(text: string) {
  sql.raw(text).append(" JOIN raw_member ON true");
}
export function constructed() {
  new Statement().append(" JOIN constructed ON true");
}
export function templateToUnknown(query: Query) {
  query.append(sql` JOIN template_argument ON true`);
}

export function clean(value: string, node: unknown) {
  const headers = new Headers();
  headers.append("accept", value);
  const params = new URLSearchParams();
  params.append(value);
  const list = ["a"];
  list.append(value);
  const other = html`<p></p>`;
  other.append(value);
  unknown.append("key", value);
  unknown.append({ node });
}
