import { query } from '@example/db';

const SORTABLE = ['name', 'created_at'] as const;
type Sortable = (typeof SORTABLE)[number];

export function castWithoutCheck(sort: string) {
  const column = sort as Sortable;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function otherValue(sort: string, other: string) {
  if (!SORTABLE.includes(other as Sortable)) throw new Error('bad sort');
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function changedValue(sort: string) {
  if (!SORTABLE.includes(sort.toLowerCase() as Sortable)) throw new Error('bad sort');
  return query(`SELECT id FROM users ORDER BY ${sort}`);
}

export function otherMember(options: { sort: string; other: string }) {
  const column = SORTABLE.includes(options.other as Sortable) ? options.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}
