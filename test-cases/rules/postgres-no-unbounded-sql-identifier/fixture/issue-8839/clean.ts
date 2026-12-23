import { query } from '@example/db';
import { sql } from '@example/sql';
import { config } from './settings';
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
