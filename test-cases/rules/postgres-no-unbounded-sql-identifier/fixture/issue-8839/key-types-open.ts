// A string enum and `keyof typeof` are not read as closed types: the copy is
// reported, as the direct use is.
import { query } from '@example/db';

enum SortColumn {
  Name = 'name',
  Created = 'created_at',
}
const COLUMNS = { name: 1, created_at: 2 } as const;

export function enumCopy(options: { sort: SortColumn }) {
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function enumDirect(options: { sort: SortColumn }) {
  return query(`SELECT id FROM users ORDER BY ${options.sort}`);
}

export function keyCopy(options: { sort: keyof typeof COLUMNS }) {
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function keyDirect(options: { sort: keyof typeof COLUMNS }) {
  return query(`SELECT id FROM users ORDER BY ${options.sort}`);
}
