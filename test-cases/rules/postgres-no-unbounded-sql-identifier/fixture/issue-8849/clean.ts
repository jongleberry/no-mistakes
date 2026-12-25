import { query } from '@example/db';

const SORTABLE = ['name', 'created_at'] as const;
const SORT_SET = new Set<string>(['name', 'created_at']);
type Sortable = (typeof SORTABLE)[number];

export function thrown(sort: string) {
  if (!SORTABLE.includes(sort as Sortable)) throw new Error('bad sort');
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function angleBracket(sort: string) {
  if (!SORTABLE.includes(<Sortable>sort)) throw new Error('bad sort');
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function satisfied(sort: Sortable | string) {
  if (!SORT_SET.has(sort satisfies string)) throw new Error('bad sort');
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function wrapped(sort: string) {
  if (!SORTABLE.includes((sort as unknown) as Sortable)) throw new Error('bad sort');
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function ternary(sort: string) {
  const column = SORTABLE.includes(sort as Sortable) ? sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function positiveIf(sort: string) {
  if (SORTABLE.includes(sort as Sortable)) {
    return query(`SELECT id FROM users ORDER BY ${sort}`);
  }
}

export function member(options: { sort: string }) {
  const column = SORTABLE.includes(options.sort as Sortable) ? options.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function thrownMember(options: { sort: string }) {
  if (!SORTABLE.includes(options.sort as Sortable)) throw new Error('bad sort');
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}
