import { query, sql as unconfigured } from '@example/db';
import { sql } from '@example/sql';
import { config } from './settings';
import type { One, Paging, Paging as Pages } from './shapes';
import { Later, type LaterType } from './shapes';
import type Fallback from './fallback';
import type DefaultAlias from './default-alias';
import type DefaultLater from './default-interface';
import type { BarrelDirection, Barrelled } from './barrel';
import { assertIdent } from './validators';

const COLUMNS = ['name', 'created_at'];
const DEFAULTS = { sort: 'name' };

export function guardedLocal(options: { sort: string }) {
  const column = options.sort;
  if (!COLUMNS.includes(column)) throw new Error('bad column');
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function guardedLet(sort: string) {
  let column = sort;
  if (!COLUMNS.includes(column)) throw new Error('bad column');
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function guardedLetMember(options: { sort: string }) {
  let column = options.sort;
  if (!COLUMNS.includes(column)) throw new Error('bad column');
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

// The inner `column` is another local: the check is about the outer one.
export function guardedBesideShadow(options: { sort: string }, flag: boolean) {
  let column = options.sort;
  if (flag) {
    let column = 'name';
    console.log(column);
  }
  if (!COLUMNS.includes(column)) throw new Error('bad column');
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function bindBesideIdentifier(options: { id: string; sort: string }) {
  const id = options.id;
  const column = options.sort;
  if (!COLUMNS.includes(column)) throw new Error('bad column');
  return query(`SELECT id FROM users WHERE id = $1 ORDER BY ${column}`, [id]);
}

export function taggedBindBesideIdentifier(options: { id: string; sort: string }) {
  const id = options.id;
  const column = options.sort;
  if (!COLUMNS.includes(column)) throw new Error('bad column');
  return query(`SELECT id FROM users WHERE ${sql`id = ${id}`.text} ORDER BY ${column}`);
}

export function guardedOr(options: { sort?: string }) {
  const column = options.sort || 'name';
  if (!COLUMNS.includes(column)) throw new Error('bad column');
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function guardedMember(options: { sort: string }) {
  if (!COLUMNS.includes(options.sort)) throw new Error('bad column');
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function guardedMemberLet(options: { sort: string }) {
  if (!COLUMNS.includes(options.sort)) throw new Error('bad column');
  let column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function guardedMemberNullish(options: { sort: string }) {
  if (!COLUMNS.includes(options.sort)) throw new Error('bad column');
  const column = options.sort ?? 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function guardedMemberOr(options: { sort: string }) {
  if (!COLUMNS.includes(options.sort)) throw new Error('bad column');
  const column = options.sort || 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function validatedLocal(options: { sort: string }) {
  const column = options.sort;
  assertIdent(column);
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function validatedCopy(options: { sort: string }) {
  const checked = assertIdent(options.sort);
  return query(`SELECT id FROM users ORDER BY ${checked}`);
}

export function finiteUnion(sort: 'name' | 'created_at') {
  const column = sort;
  let other = sort;
  return query(`SELECT id FROM users ORDER BY ${column}, ${other}`);
}

export function literalObject() {
  const options = { sort: 'name' };
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function numberParameter(position: number) {
  const column = position;
  let other = position;
  return query(`SELECT id, name FROM users ORDER BY ${column}, ${other}`);
}

export function bindOnly(options: { id: string }) {
  const value = options.id;
  let other = options.id;
  return query('SELECT id FROM users WHERE id = $1 OR parent = $2', [value, other]);
}

export function taggedBindOnly(options: { id: string }) {
  const value = options.id;
  return query(sql`SELECT id FROM users WHERE id = ${value}`);
}

// Parameters elsewhere in the file share names with the locals above and below.
export function otherParameters(options: string, sort: string, DEFAULTS: unknown, config: unknown) {
  return [options, sort, DEFAULTS, config];
}

export function moduleObject() {
  const column = DEFAULTS.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function importedObject() {
  const table = config.table;
  return query(`SELECT id FROM ${table}`);
}

export function literalLet() {
  let column = 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function guardedParameterNullish(sort: string) {
  if (!COLUMNS.includes(sort)) throw new Error('bad column');
  const column = sort ?? 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function guardedParameterOr(sort: string) {
  if (!COLUMNS.includes(sort)) throw new Error('bad column');
  const column = sort || 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

// Values outside an identifier position are bind values.
const USERS = 'users';
const TABLES = [{ name: 'users' }, { name: 'orders' }];
const LIMIT = 20;

export function memberLimit(options: { limit: number }) {
  const limit = options.limit;
  return query(`SELECT id FROM ${USERS} LIMIT ${limit}`);
}

export function directMemberLimit(options: { limit: number }) {
  return query(`SELECT id FROM ${USERS} LIMIT ${options.limit}`);
}

export function memberLimitFallbacks(options: { limit?: string }, flag: boolean) {
  const nullish = options.limit ?? '20';
  const either = options.limit || '20';
  const ternary = flag ? options.limit : '20';
  const named = options.limit ?? LIMIT;
  const text = `${options.limit}`;
  return query(
    `SELECT id FROM ${USERS} LIMIT ${nullish} OFFSET ${either} + ${ternary} + ${named} + ${text}`,
  );
}

export function parameterLimitFallbacks(raw: string, flag: boolean) {
  const nullish = raw ?? '20';
  const either = raw || '20';
  const ternary = flag ? raw : '20';
  return query(`SELECT id FROM ${USERS} LIMIT ${nullish} OFFSET ${either} + ${ternary}`);
}

export function patternLimit(options: { limit?: number }) {
  const { limit = 20 } = options;
  return query(`SELECT id FROM ${USERS} LIMIT ${limit}`);
}

export function rewrittenLimit(options: { limit: number }) {
  let limit = 20;
  if (options.limit) limit = options.limit;
  return query(`SELECT id FROM ${USERS} LIMIT ${limit}`);
}

export function checkedSortWithLimit(options: { sort: string; limit: number }) {
  if (!COLUMNS.includes(options.sort)) throw new Error('bad column');
  const limit = options.limit;
  return query(`SELECT id FROM users ORDER BY ${options.sort} LIMIT ${limit}`);
}

export function unconfiguredTag(options: { id: string }) {
  const id = options.id;
  return query(unconfigured`SELECT id FROM ${USERS} WHERE id = ${id}`);
}

// A callback over a bounded collection gets bounded elements.
export function closedElements() {
  return TABLES.map((item) => {
    const name = item.name;
    return query(`SELECT count(*) FROM ${name}`);
  });
}

export function closedPatternElements() {
  return TABLES.filter((entry) => entry.name).map((item) => {
    const { name } = item;
    return query(`SELECT count(*) FROM ${name}`);
  });
}

export function entryElements() {
  return Object.entries({ first: { name: 'users' } }).map((entry) => {
    const name = entry[1].name;
    return query(`SELECT count(*) FROM ${name}`);
  });
}

export function resolvedElements(load: () => Promise<{ name: string }>) {
  return load().then((row) => {
    const name = row.name;
    return query(`SELECT count(*) FROM ${name}`);
  });
}

// A member whose declared type is closed stays closed when it is copied.
type Sort = 'name' | 'created_at';
type Count = number;
const LISTED = ['name', 'created_at'] as const;
interface Listing {
  sort: Sort;
  part: Count;
  column: (typeof LISTED)[number];
  filter?: { order: 'asc' | 'desc' };
}

export function unionTypedMember(options: { sort: 'name' | 'created_at' }) {
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function interfaceMembers(options: Listing) {
  const column = options.sort;
  const part = options.part;
  const listed = options.column;
  query(`SELECT id FROM events_${part}`);
  query(`SELECT id FROM users ORDER BY ${column}`);
  return query(`SELECT id FROM users ORDER BY ${listed}`);
}

export function nestedTypedMember(options: Listing) {
  const order = options.filter.order ?? 'asc';
  const filter = options.filter;
  const again = filter.order;
  query(`SELECT id FROM users ORDER BY ${order}`);
  return query(`SELECT id FROM users ORDER BY ${again}`);
}

export function renamedTypedMember(options: Listing) {
  const { sort: chosen } = options;
  return query(`SELECT id FROM users ORDER BY ${chosen}`);
}

export function patternTypedMember({ filter }: { filter: { order: 'asc' } }) {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function importedMembers(options: Paging) {
  const part = options.part;
  const direction = options.direction;
  query(`SELECT id FROM events_${part}`);
  return query(`SELECT id FROM users ORDER BY ${direction}`);
}

// An imported interface is read like an imported type alias.
export function typeImported(options: One) {
  const typedSort = options.sort;
  return query(`SELECT id FROM users ORDER BY ${typedSort}`);
}

export function typeImportedNumber(options: One) {
  const page = options.page;
  return query(`SELECT id FROM events_${page}`);
}

export function valueImported(options: Later) {
  const page = options.page;
  return query(`SELECT id FROM events_${page}`);
}

export function laterTypeExported(options: LaterType) {
  const page = options.page;
  return query(`SELECT id FROM events_${page}`);
}

export function renamedImport(options: Pages) {
  const part = options.part;
  return query(`SELECT id FROM events_${part}`);
}

export function defaultInterface(options: Fallback) {
  const page = options.page;
  return query(`SELECT id FROM events_${page}`);
}

export function barrelInterface(options: Barrelled) {
  const barrelSort = options.sort;
  return query(`SELECT id FROM users ORDER BY ${barrelSort}`);
}

export function barrelAliasMember(options: { direction: BarrelDirection }) {
  const direction = options.direction;
  return query(`SELECT id FROM users ORDER BY ${direction}`);
}

export function indexedAccess(options: { direction: Paging['direction'] }) {
  const direction = options.direction;
  return query(`SELECT id FROM users ORDER BY ${direction}`);
}

interface Wrapper {
  direction: Paging['direction'];
  page: One['page'];
}

export function wrappedIndexedAccess(options: Wrapper) {
  const direction = options.direction;
  const page = options.page;
  query(`SELECT id FROM events_${page}`);
  return query(`SELECT id FROM users ORDER BY ${direction}`);
}

// A check of a destructured parameter proves it.
export function checkedPattern({ sort }: { sort: string }) {
  if (!COLUMNS.includes(sort)) throw new Error('bad column');
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function copiedCheckedPattern({ sort }: { sort: string }) {
  if (!COLUMNS.includes(sort)) throw new Error('bad column');
  const column = sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function reducedFromLiteral() {
  return TABLES.reduce(
    (total, item) => {
      const name = total.name;
      query(`SELECT count(*) FROM ${name}`);
      return total;
    },
    { name: 'users' },
  );
}

export function separateDefaultAlias(options: DefaultAlias) {
  const aliasSort = options.sort;
  return query(`SELECT id FROM users ORDER BY ${aliasSort}`);
}

export function separateDefaultInterface(options: DefaultLater) {
  const laterSort = options.sort;
  return query(`SELECT id FROM users ORDER BY ${laterSort}`);
}

type NullableSort = 'name' | 'created_at' | null;
interface NullableInput {
  sort: 'name' | 'created_at' | null;
  order?: 'asc' | 'desc' | null;
}

export function nullishRemovesNull(options: { sort: 'name' | 'created_at' | null }) {
  const nullSort = options.sort ?? 'name';
  return query(`SELECT id FROM users ORDER BY ${nullSort}`);
}

export function orRemovesNull(options: { sort: 'name' | 'created_at' | null }) {
  const orSort = options.sort || 'name';
  return query(`SELECT id FROM users ORDER BY ${orSort}`);
}

export function nullWithoutFallback(options: { sort: 'name' | 'created_at' | null }) {
  const bareSort = options.sort;
  return query(`SELECT id FROM users ORDER BY ${bareSort}`);
}

export function undefinedArm(options: { sort: 'name' | 'created_at' | undefined }) {
  const undefinedSort = options.sort ?? 'name';
  const orUndefined = options.sort || 'name';
  const bareUndefined = options.sort;
  return query(
    `SELECT id FROM users ORDER BY ${undefinedSort}, ${orUndefined}, ${bareUndefined}`,
  );
}

export function nullableNumber(options: { column: number | null | undefined }) {
  const nullableColumn = options.column ?? 1;
  return query(`SELECT id FROM users ORDER BY ${nullableColumn}`);
}

export function nullableAliases(
  first: { sort: NullableSort },
  second: NullableInput,
  third: { sort: (typeof LISTED)[number] | null },
) {
  const aliasSort = first.sort ?? 'name';
  const interfaceSort = second.sort ?? 'name';
  const optionalOrder = second.order ?? 'asc';
  const listSort = third.sort ?? 'name';
  return query(
    `SELECT id FROM users ORDER BY ${aliasSort}, ${interfaceSort}, ${optionalOrder}, ${listSort}`,
  );
}

export function nullableObjects(options: { page: { sort: 'name' | 'created_at' } | null } | null) {
  const innerSort = options!.page!.sort ?? 'name';
  return query(`SELECT id FROM users ORDER BY ${innerSort}`);
}
