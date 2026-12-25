import type { SQLStatement } from "sql-template-strings";
import { sql } from "@example/db";
import { log } from "@example/log";

// This tag writes a fragment into the text, and binds any other value.
export function scoped({ ownerId, filter }: { ownerId: string; filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE owner_id = ${ownerId} AND ${filter}`;
}

export function filtered({ filter }: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}

export function appended({ filter }: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE `.append(filter);
}

export function positional(filter: SQLStatement) {
  const statement = sql`SELECT id FROM members`;
  return sql`${statement} WHERE ${filter}`;
}

export function listed(filters: SQLStatement[]) {
  const statement = sql`SELECT id FROM members`;
  return sql`${statement} WHERE ${filters}`;
}

export function open({ filter }: { filter: SQLStatement }) {
  return sql``.append(filter);
}

export interface Options {
  ownerId: string;
  filter: SQLStatement;
}
export function named({ ownerId, filter }: Options) {
  const statement = sql`SELECT id FROM members WHERE owner_id = ${ownerId}`;
  return sql`${statement} AND ${filter}`;
}

function whole(args: Options) {
  const statement = sql`SELECT id FROM members WHERE owner_id = ${args.ownerId}`;
  return sql`${statement} AND ${args.filter}`;
}
export function spread(options: Options) {
  return whole({ ...options, filter: sql`active FOR UPDATE` });
}
// The object is spread once more before the fragment is read.
function again(args: Options) {
  return whole({ ...args });
}
export function spreadAgain(options: Options) {
  return again({ ...options, filter: sql`active FOR UPDATE` });
}
function replaced(args: Options, others: Options) {
  return whole({ ...args, ...others });
}
export function spreadOver(options: Options, others: Options) {
  return replaced({ ...options, filter: sql`active FOR UPDATE` }, others);
}
function wholeInside(args: { inside: Options }) {
  return whole(args.inside);
}
export function spreadInside(options: Options) {
  return wholeInside({ ...options, inside: { ownerId: "1", filter: sql`active FOR UPDATE` } });
}
function each(args: { filters: SQLStatement[] }) {
  return listed(args.filters);
}
export function spreadList(options: Options) {
  return each({ ...options, filters: [sql`active FOR UPDATE`] });
}

// The caller may replace this fragment, or keep it, and this tag writes it into
// the text. The helper that uses it may destructure it, or not.
interface Tail {
  tail: SQLStatement;
}
function appendedTail({ tail }: Tail) {
  return sql`SELECT id FROM t`.append(tail);
}
function replacedTail(args: Tail, others: Tail) {
  return appendedTail({ ...args, ...others });
}
export function appendedDefault(options: Tail) {
  return replacedTail({ ...options, tail: sql` FOR UPDATE` }, options);
}
function wholeTail(args: Tail) {
  return sql`SELECT id FROM t`.append(args.tail);
}
export function appendedWhole(options: Tail) {
  return wholeTail({ tail: sql` FOR UPDATE`, ...options });
}
export function filteredDefault(options: Options) {
  return filtered({ filter: sql`active FOR UPDATE`, ...options });
}
function wholeFilter(args: { filter: SQLStatement }) {
  return sql`SELECT id FROM members WHERE ${args.filter}`;
}
export function filteredWhole(options: Options) {
  return wholeFilter({ filter: sql`active FOR UPDATE`, ...options });
}
export function filteredInPlace(options: Options) {
  const settings = { filter: sql`active FOR UPDATE`, ...options };
  return sql`SELECT id FROM members WHERE ${settings.filter}`;
}
export function filteredList(options: Options) {
  const settings = { filter: sql`active FOR UPDATE`, ...options };
  return sql`SELECT id FROM members WHERE ${[settings.filter]}`;
}
function defaultsOf(label: string) {
  const filter = sql`active FOR UPDATE`;
  return { label, filter };
}
export function filteredResult(label: string) {
  const settings = defaultsOf(label);
  return sql`SELECT id FROM members WHERE ${settings.filter}`;
}

// The fragment is known here, so its lock is read through the same helpers.
export function filteredKnown() {
  return filtered({ filter: sql`active FOR UPDATE` });
}
export function filteredClean() {
  return filtered({ filter: sql`active` });
}
export function filteredWholeKnown() {
  return wholeFilter({ filter: sql`active FOR UPDATE` });
}

// The caller may replace these defaults. The text is known only where the
// default is tested, not where it is written.
interface Listing {
  kind: string;
}
export function ordered(listing: Listing) {
  const settings = { order: sql`created_at DESC`, ...listing };
  return sql`SELECT id FROM members ORDER BY ${settings.order} FOR UPDATE`;
}
export function tested(listing: Listing) {
  const settings = { lock: sql`x`, ...listing };
  if (settings.lock) return sql`SELECT id FROM members FOR UPDATE`;
  return sql`SELECT id FROM members FOR SHARE`;
}
function page(args: Listing & { order: unknown }) {
  return sql`SELECT id FROM members ORDER BY ${args.order} FOR UPDATE`;
}
export function paged(listing: Listing) {
  return page({ order: sql`created_at DESC`, ...listing });
}
export function orderedAfterLog(listing: Listing) {
  const settings = { order: sql`created_at DESC`, ...listing };
  log(settings);
  return sql`SELECT id FROM members ORDER BY ${settings.order} FOR UPDATE`;
}
export function orderedAfterLoggedValue(listing: Listing) {
  const settings = { order: sql`created_at DESC`, ...listing };
  log(settings.order);
  return sql`SELECT id FROM members ORDER BY ${settings.order} FOR UPDATE`;
}
export function pagedAfterLog(listing: Listing) {
  const settings = { order: sql`created_at DESC`, ...listing };
  log(settings);
  return page(settings);
}
function picked(listing: Listing) {
  const settings = { order: sql`created_at DESC`, ...listing };
  log(settings);
  if (listing.kind) return sql`id`;
  return settings.order;
}
export function pickedAfterLog(listing: Listing) {
  log(listing);
  return sql`SELECT id FROM members ORDER BY ${picked(listing)} FOR UPDATE`;
}

// The result is a boolean, which must not read as `undefined`.
export function isActive(status: string) {
  const active = "active";
  return status === active;
}
export function gated({ status }: { status: string }) {
  const statement = sql`SELECT id FROM members`;
  if (isActive(status)) statement.append(sql` FOR UPDATE`);
  return statement;
}
