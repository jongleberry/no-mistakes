import { query } from '@example/db';
import type {
  PatternAlias,
  PatternInput as RenamedInput,
  PatternMember,
  PatternObject,
} from './shapes';

type LocalInput = { filter: { order: 'asc' | 'desc' } };

export function importedInterface({ filter }: RenamedInput) {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function importedAlias({ filter }: PatternAlias) {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function importedMember({ filter }: { filter: { order: PatternMember } }) {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function importedObject({ filter }: { filter: PatternObject }) {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function localAlias({ filter }: LocalInput) {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}
