// A shadowed `Object.freeze` must not be trusted for `keyof typeof X`.
import { query } from '@example/db';
import { Object } from './fake-object';

const FROZEN_KEYS = Object.freeze({ name: 1, created_at: 2 });

export function shadowedFrozenKeyof(o: { sort: keyof typeof FROZEN_KEYS }) {
  return query(`SELECT id FROM users ORDER BY ${o.sort}`);
}
