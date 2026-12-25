import { query } from '@example/db';

const SORTABLE = ['name', 'created_at'];

export function shadowedList(options: { sort: string }, SORTABLE: string[]) {
  const column = SORTABLE.includes(options.sort) ? options.sort : 'name';
  return query(`SELECT id FROM users ORDER BY ${column}`);
}
