import type { SQLStatement } from "sql-template-strings";
import { sql } from "@example/db";

// This tag writes a fragment into the text, and binds any other value.
interface Args {
  kind: string;
  tail: SQLStatement;
}
function appended({ tail }: { tail: SQLStatement }) {
  return sql`SELECT 1`.append(tail);
}
function filtered({ tail }: { tail: SQLStatement }) {
  return sql`SELECT 1 WHERE ${tail}`;
}
function appendedWhole(args: { tail: SQLStatement }) {
  return sql`SELECT 1`.append(args.tail);
}
function filteredWhole(args: { tail: SQLStatement }) {
  return sql`SELECT 1 WHERE ${args.tail}`;
}
function appendedOwn(tail: SQLStatement) {
  return sql`SELECT 1`.append(tail);
}
function filteredOwn(tail: SQLStatement) {
  return sql`SELECT 1 WHERE ${tail}`;
}

// A later spread may replace the fragment, or keep it.
export function toAppended(options: Args) {
  return appended({ tail: sql` FOR UPDATE`, ...options });
}
export function toFiltered(options: Args) {
  return filtered({ tail: sql`x FOR UPDATE`, ...options });
}
export function toAppendedWhole(options: Args) {
  return appendedWhole({ tail: sql` FOR UPDATE`, ...options });
}
export function toFilteredWhole(options: Args) {
  return filteredWhole({ tail: sql`x FOR UPDATE`, ...options });
}
export function toAppendedOwn(options: Args) {
  const settings = { tail: sql` FOR UPDATE`, ...options };
  return appendedOwn(settings.tail);
}
export function toFilteredOwn(options: Args) {
  const settings = { tail: sql`x FOR UPDATE`, ...options };
  return filteredOwn(settings.tail);
}
export function inPlace(options: Args) {
  const settings = { tail: sql`x FOR UPDATE`, ...options };
  return sql`SELECT 1 WHERE ${settings.tail}`;
}

// A result that holds a builder still holds it for the caller.
export function same(details: object) {
  sql`SELECT 1`;
  return details;
}
export function copied(details: object) {
  sql`SELECT 1`;
  return { ...details };
}
export function listed(tail: SQLStatement) {
  sql`SELECT 1`;
  return [tail];
}
export function labelled(tail: SQLStatement) {
  const text = sql`SELECT 1`;
  return { text, tail };
}
export function own() {
  const tail = sql`x FOR UPDATE`;
  return { tail };
}
export function readsOwn() {
  return sql`SELECT 1 WHERE ${own().tail}`;
}
export function paged({ limit }: { limit?: number }) {
  return sql`SELECT 1 LIMIT ${limit}`;
}
export function merged(options: Args, others: Args) {
  const tail = sql` LIMIT 1`;
  const first = { paging: { tail }, ...options };
  const second = { sorting: { other: sql`x` }, ...others };
  unknown({ ...first.paging, ...second.sorting }.tail);
  return sql`SELECT 1`.append(tail);
}
export function writtenLast(options: Args) {
  const tail = sql` LIMIT 1`;
  const first = { paging: { tail }, ...options };
  unknown({ ...first.paging, tail: null }.tail);
  return sql`SELECT 1`.append(tail);
}
