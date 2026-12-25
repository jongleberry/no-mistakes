// Types that name themselves, as code can during an edit. TypeScript rejects
// them. They close nothing, so each copy is reported, and the check ends.
import { query } from '@example/db';

type Self = Self['x'];
type Left = Right['x'];
type Right = Left['y'];

export function selfMember(options: { sort: Self }) {
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function selfParameter(options: Self) {
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}

export function eachOther(options: { sort: Left }) {
  const column = options.sort;
  return query(`SELECT id FROM users ORDER BY ${column}`);
}
