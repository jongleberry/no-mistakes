// Checked optional chains, checked/closed values placed into objects
// (including issue #9248 optional and defaulted parameters), bind values read
// from spread copies and plain object literals, and closed declared types.
// No query in this file is reported.
import { query } from '@example/db';
import { ImportedSortEnum } from './widened-objects';

const ALLOWED = ['name', 'created_at'];
const USERS = 'users';
type Sort = 'name' | 'created_at';

interface Page {
  sort: Sort;
}
interface OptionalPage {
  sort?: Sort;
}
interface ExtendedPage extends Page {
  limit: number;
}
enum SortEnum {
  Name = 'name',
  Created = 'created_at',
}
const COLUMN_KEYS = { name: 1, created_at: 2 } as const;
const COLUMN_VALUES = { name: 'name', created: 'created_at' } as const;
const DEFAULTS: Page = { sort: 'name' };

// Checked optional chains.
export function checkedTernary(o: { page?: { sort: string } }) {
  const v = ALLOWED.includes(o.page?.sort as string) ? o.page?.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${v}`);
}

export function checkedTernaryNonNull(o: { page?: { sort: string } }) {
  const v = ALLOWED.includes(o.page?.sort!) ? o.page?.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${v}`);
}

export function checkedAndTernary(o: { page?: { sort: string } }) {
  const v = o.page?.sort && ALLOWED.includes(o.page?.sort) ? o.page?.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${v}`);
}

export function checkedExitGuard(o: { page?: { sort: string } }) {
  if (!o.page?.sort || !ALLOWED.includes(o.page?.sort)) throw new Error('bad');
  return query(`SELECT id FROM users ORDER BY ${o.page?.sort}`);
}

export function checkedExitGuardCopy(o: { page?: { sort: string } }) {
  if (!o.page?.sort || !ALLOWED.includes(o.page?.sort)) throw new Error('bad');
  const v = o.page?.sort;
  return query(`SELECT id FROM users ORDER BY ${v}`);
}

export function checkedLetAssign(o: { page?: { sort: string } }) {
  let v = 'name';
  if (ALLOWED.includes(o.page?.sort as string)) v = o.page?.sort as string;
  return query(`SELECT id FROM users ORDER BY ${v}`);
}

export function checkedCoalesceTernary(o: { page?: { sort: string } }) {
  const v = ALLOWED.includes(o.page?.sort ?? '') ? o.page?.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${v}`);
}

export function checkedInequalityExitGuard(o: { page?: { sort: string } }) {
  if (o.page?.sort !== undefined && !ALLOWED.includes(o.page.sort)) throw new Error('bad');
  return query(`SELECT id FROM users ORDER BY ${o.page?.sort ?? 'name'}`);
}

// Checked or closed values put into objects.
export function checkedSpreadInline(o: { sort: string; limit: number }) {
  const all = { ...o, sort: ALLOWED.includes(o.sort) ? o.sort : 'name' };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function checkedSpreadLocal(o: { sort: string; limit: number }) {
  const sort = ALLOWED.includes(o.sort) ? o.sort : 'name';
  const all = { ...o, sort };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function checkedSpreadAfterGuard(o: { sort: string; limit: number }) {
  if (!ALLOWED.includes(o.sort)) throw new Error('bad');
  const all = { ...o };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function checkedPlainObjectInline(o: { sort: string; limit: number }) {
  const all = { sort: ALLOWED.includes(o.sort) ? o.sort : 'name' };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function checkedPlainObjectAfterGuard(sort: string) {
  if (!ALLOWED.includes(sort)) throw new Error('bad');
  const all = { sort };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function optionalParamSpread(o: { limit: number }, sort?: Sort) {
  const all = { ...o, sort: sort ?? 'name' };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function defaultedParamSpread(o: { limit: number }, sort: Sort = 'name') {
  const all = { ...o, sort };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function optionalParamObject(sort?: Sort) {
  const all = { sort: sort ?? 'name' };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function requiredParamSpread(o: { limit: number }, sort: Sort) {
  const all = { ...o, sort };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

// Bind values read from spread copies and plain object literals.
export function bindFromSpread(o: { id: string }) {
  const all = { ...o };
  return query(`SELECT id FROM ${USERS} WHERE id = ${all.id}`);
}

export function bindFromSpreadCopy(o: { id: string }) {
  const all = { ...o };
  const id = all.id;
  return query(`SELECT id FROM ${USERS} WHERE id = ${id}`);
}

export function bindFromPlainObject(o: { id: string }) {
  const all = { id: o.id };
  return query(`SELECT id FROM ${USERS} WHERE id = ${all.id}`);
}

// Closed declared types.
export function enumChain(o: { page?: { sort: SortEnum } }) {
  return query(`SELECT id FROM users ORDER BY ${o.page?.sort}`);
}

export function enumSpread(o: { sort: SortEnum }) {
  const all = { ...o };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function keyofChain(o: { page?: { sort: keyof typeof COLUMN_KEYS } }) {
  return query(`SELECT id FROM users ORDER BY ${o.page?.sort}`);
}

export function keyofSpread(o: { sort: keyof typeof COLUMN_KEYS }) {
  const all = { ...o };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function objectValuesChain(o: { page?: { sort: (typeof COLUMN_VALUES)[keyof typeof COLUMN_VALUES] } }) {
  return query(`SELECT id FROM users ORDER BY ${o.page?.sort}`);
}

export function partialSpread(o: Partial<Page>) {
  const all = { ...DEFAULTS, ...o };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function pickSpread(o: Pick<Page, 'sort'>) {
  const all = { ...o };
  return query(`SELECT id FROM users ORDER BY ${all.sort}`);
}

export function readonlyChain(o: { page?: Readonly<Page> }) {
  return query(`SELECT id FROM users ORDER BY ${o.page?.sort}`);
}

export function requiredChain(o: { page?: Required<OptionalPage> }) {
  return query(`SELECT id FROM users ORDER BY ${o.page?.sort}`);
}

export function extendsChain(o: { page?: ExtendedPage }) {
  return query(`SELECT id FROM users ORDER BY ${o.page?.sort}`);
}

const PLAIN_KEYS = { name: 1, created_at: 2 };
const SATISFIED_KEYS = { name: 1, created_at: 2 } satisfies Record<string, number>;
const FROZEN_BUILTIN_KEYS = Object.freeze({ name: 1, created_at: 2 });
const FROZEN_CONST_VALUES = Object.freeze({ name: 'name', created: 'created_at' } as const);
const SATISFIED_CONST_VALUES = ({ name: 'name', created: 'created_at' } as const) satisfies Record<
  string,
  string
>;

export function keyofPlainObject(o: { sort: keyof typeof PLAIN_KEYS }) {
  return query(`SELECT id FROM users ORDER BY ${o.sort}`);
}

export function keyofSatisfies(o: { sort: keyof typeof SATISFIED_KEYS }) {
  return query(`SELECT id FROM users ORDER BY ${o.sort}`);
}

export function keyofFrozenBuiltin(o: { sort: keyof typeof FROZEN_BUILTIN_KEYS }) {
  return query(`SELECT id FROM users ORDER BY ${o.sort}`);
}

export function objectValuesFrozenConst(
  col: (typeof FROZEN_CONST_VALUES)[keyof typeof FROZEN_CONST_VALUES],
) {
  return query(`SELECT id FROM users ORDER BY ${col}`);
}

export function objectValuesSatisfiesConst(
  col: (typeof SATISFIED_CONST_VALUES)[keyof typeof SATISFIED_CONST_VALUES],
) {
  return query(`SELECT id FROM users ORDER BY ${col}`);
}

export function enumDefaultLocal(sort: SortEnum = SortEnum.Name) {
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function enumDefaultImported(sort: ImportedSortEnum = ImportedSortEnum.Name) {
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

const CONST_PROP_VALUES = {
  name: ('name' as const)!,
  created: 'created_at' satisfies string,
  title: `title`,
} as const;

export function objectValuesConstProp(
  col: (typeof CONST_PROP_VALUES)[keyof typeof CONST_PROP_VALUES],
) {
  return query(`SELECT id FROM users ORDER BY ${col}`);
}

function copyClosedSpread(options: Page) {
  return { ...options };
}

function mergeClosedSpread(options: Partial<Page>) {
  return { ...DEFAULTS, ...options };
}

function overrideSpread(options: { sort: string }) {
  return { ...options, sort: 'name' };
}

export function helperClosedSpreadCopy(options: Page) {
  const copied = copyClosedSpread(options);
  const order = copied.sort;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function helperClosedSpreadMerge(options: Partial<Page>) {
  const merged = mergeClosedSpread(options);
  const order = merged.sort;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function helperOverrideSpread(options: { sort: string }) {
  const overridden = overrideSpread(options);
  const order = overridden.sort;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}
