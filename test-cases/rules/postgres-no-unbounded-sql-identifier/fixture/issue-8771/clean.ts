import { query } from '@example/db';
import { IMPORTED } from './lists';

const SORTABLE = ['name', 'created_at'];
const SORT_SET = new Set(['name', 'created_at']);
const FROZEN = ['name', 'created_at'] as const;

export function ternary(sort: string) {
  const column = SORTABLE.includes(sort) ? sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function setTernary(sort: string) {
  const column = SORT_SET.has(sort) ? sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function inTemplate(sort: string) {
  return query(`SELECT id FROM users ORDER BY ${SORTABLE.includes(sort) ? sort : 'name'}`);
}

export function frozen(sort: string) {
  const column = FROZEN.includes(sort) ? sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function imported(sort: string) {
  const column = IMPORTED.includes(sort) ? sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function positiveIf(sort: string) {
  if (SORTABLE.includes(sort)) {
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
  return query('SELECT id FROM users ORDER BY name');
}

export function withoutBlock(sort: string) {
  if (SORT_SET.has(sort)) return query(`SELECT id FROM users ORDER BY ${sort}`);
  return query('SELECT id FROM users ORDER BY name');
}

export function predicate(sort: string) {
  if (SORTABLE.some((item) => item === sort)) {
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export function conjunction(sort: string, enabled: boolean, admin: boolean) {
  if (enabled && (SORTABLE.includes(sort) && admin)) {
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export function negatedTernary(sort: string) {
  const column = !SORTABLE.includes(sort) ? 'name' : sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function negatedElse(sort: string, locked: boolean) {
  if (locked || !SORTABLE.includes(sort)) {
    return query('SELECT id FROM users ORDER BY name');
  } else {
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export function elseIf(sort: string, locked: boolean) {
  if (locked) {
    return query('SELECT id FROM users ORDER BY name');
  } else if (SORTABLE.includes(sort)) {
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export const arrow = (sort: string) =>
  SORTABLE.includes(sort)
    ? query(`SELECT id FROM users ORDER BY ${sort}`)
    : query('SELECT id FROM users ORDER BY name');

export function member(options: { sort: string }) {
  const column = SORTABLE.includes(options.sort) ? options.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}
