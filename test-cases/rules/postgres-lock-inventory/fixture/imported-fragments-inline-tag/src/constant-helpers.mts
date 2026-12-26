import type { SQLStatement } from "sql-template-strings";
import { sql } from "@example/db";
import { ACTIVE_LOCKED, MAX_PAGE_SIZE } from "./constants.mts";

const ACTIVE = sql`active FOR UPDATE`;
const PAGE_SIZE = 50;
const KIND = "member";

interface Options {
  filter: SQLStatement;
}
interface Paging {
  kind: string;
  limit: number;
}

// The caller may replace the constant, or keep it, and this tag writes it into
// the text.
export function constantInPlace(options: Partial<Options>) {
  const settings = { filter: ACTIVE, ...options };
  return sql`SELECT id FROM members WHERE ${settings.filter}`;
}
function whole(args: Options) {
  return sql`SELECT id FROM members WHERE ${args.filter}`;
}
export function constantGiven(options: Partial<Options>) {
  return whole({ filter: ACTIVE, ...options });
}
function own(filter: SQLStatement) {
  return sql`SELECT id FROM members WHERE ${filter}`;
}
export function constantMember(options: Partial<Options>) {
  const settings = { filter: ACTIVE, ...options };
  return own(settings.filter);
}
export function constantList(options: Partial<Options>) {
  const settings = { filter: ACTIVE, ...options };
  return sql`SELECT id FROM members WHERE ${[settings.filter]}`;
}
export function constantNested(options: object) {
  const settings = { search: { filter: ACTIVE }, ...options };
  return sql`SELECT id FROM members WHERE ${settings.search.filter}`;
}
export function constantInsideList(options: object) {
  const settings = { filters: [ACTIVE], ...options };
  return sql`SELECT id FROM members WHERE ${settings.filters}`;
}
export function importedInPlace(options: Partial<Options>) {
  const settings = { filter: ACTIVE_LOCKED, ...options };
  return sql`SELECT id FROM members WHERE ${settings.filter}`;
}
export function importedGiven(options: Partial<Options>) {
  return whole({ filter: ACTIVE_LOCKED, ...options });
}
// The constant is known to stay, but its text is not read here.
export function constantAfter(options: Partial<Options>) {
  return whole({ ...options, filter: ACTIVE });
}
export function constantAlone() {
  return sql`SELECT id FROM members WHERE ${[ACTIVE]}`;
}

// The fragment comes from a default, or from a helper that reads the property.
export function defaulted(options: Partial<Options>, settings = { filter: sql`active FOR UPDATE`, ...options }) {
  return sql`SELECT id FROM members WHERE ${settings.filter}`;
}
function filterOf(options: Partial<Options>) {
  const settings = { filter: sql`active FOR UPDATE`, ...options };
  return settings.filter;
}
export function returned(options: Partial<Options>) {
  return sql`SELECT id FROM members WHERE ${filterOf(options)}`;
}
function constantOf(options: Partial<Options>) {
  const settings = { filter: ACTIVE, ...options };
  return settings.filter;
}
export function returnedConstant(options: Partial<Options>) {
  return sql`SELECT id FROM members WHERE ${constantOf(options)}`;
}
export function importedDefaulted(options: Partial<Options>, settings = { filter: ACTIVE_LOCKED, ...options }) {
  return sql`SELECT id FROM members WHERE ${settings.filter}`;
}
function importedOf(options: object) {
  const settings = { search: { filter: ACTIVE_LOCKED }, ...options };
  return settings.search.filter;
}
export function importedReturned(options: object) {
  return sql`SELECT id FROM members WHERE ${importedOf(options)}`;
}
export function readInPlace(options: Partial<Options>) {
  return sql`SELECT id FROM members WHERE ${{ filter: ACTIVE, ...options }.filter}`;
}
export function readOptional(options: Partial<Options>, settings = { filter: ACTIVE, ...options }) {
  return sql`SELECT id FROM members WHERE ${settings?.filter}`;
}
export function readByKey(options: Partial<Options>, settings = { filter: ACTIVE, ...options }) {
  return sql`SELECT id FROM members WHERE ${settings["filter"]}`;
}

// A number or text is bound, whether the caller replaces it or not.
export function pageInPlace(options: Partial<Paging>) {
  const settings = { kind: KIND, limit: PAGE_SIZE, ...options };
  return sql`SELECT id FROM members WHERE kind = ${settings.kind} LIMIT ${settings.limit}`;
}
function page(args: { limit: number }) {
  return sql`SELECT id FROM members LIMIT ${args.limit}`;
}
export function pageGiven(options: Paging) {
  return page({ ...options, limit: PAGE_SIZE });
}
export function pageAlone() {
  return sql`SELECT id FROM members LIMIT ${PAGE_SIZE}`;
}
export function pageLocked(options: Partial<Paging>) {
  const settings = { limit: PAGE_SIZE, ...options };
  return sql`SELECT id FROM members LIMIT ${settings.limit} FOR UPDATE`;
}
function limitOf(options: Partial<Paging>) {
  const settings = { limit: PAGE_SIZE, ...options };
  return settings.limit;
}
export function pageReturned(options: Partial<Paging>) {
  return sql`SELECT id FROM members LIMIT ${limitOf(options)}`;
}
// An imported number is a bound value, same as one of the file's own.
export function pageImported(options: Partial<Paging>) {
  return page({ limit: MAX_PAGE_SIZE, ...options });
}
