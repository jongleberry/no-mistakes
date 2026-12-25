import { query } from '@example/db';

const SORTABLE = ['name', 'created_at'];

export function shadowedList(sort: string, SORTABLE: string[]) {
  const column = SORTABLE.includes(sort) ? sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}
