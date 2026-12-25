// Checked optional chains, checked/closed values placed into objects
// (including issue #9248 optional and defaulted parameters), bind values read
// from spread copies and plain object literals, and closed declared types.
// No query in this file is reported.
import { query } from '@example/db';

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

// Finding 2: checked optional chains.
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

// Finding 3: checked or closed values put into objects.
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

// Finding 4: bind values read from spread copies and plain object literals.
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

// Finding 5: newly supported closed declared types.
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
