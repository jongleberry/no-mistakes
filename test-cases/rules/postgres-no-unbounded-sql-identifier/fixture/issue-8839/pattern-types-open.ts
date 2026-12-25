import { query } from '@example/db';
import type { OpenPatternInput, OpenPatternMember } from './shapes';

export function openInterface({ filter }: OpenPatternInput) {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}

export function openMember({ filter }: { filter: { order: OpenPatternMember } }) {
  const order = filter.order;
  return query(`SELECT id FROM users ORDER BY ${order}`);
}
