import { sql, write } from '@example/db';
import { allowedIdentifier } from '@example/identifiers';

const TABLES = { runs_a: 'runs_a' } as const;
const NAMES = ['runs_a'] as const;

export function indexedSet() {
  return write(sql`DROP TABLE `.append(TABLES[new Set(['runs_a'])[0]]));
}

export function indexedArray() {
  return write(sql`DROP TABLE `.append(NAMES[0]));
}

export function setAllowlist(table: string) {
  return write(sql`DROP TABLE `.append(allowedIdentifier(table, new Set(new Set(['runs_a'])))));
}

export function stringIterableAllowlist(table: string) {
  return write(sql`DROP TABLE `.append(allowedIdentifier(table, new Set('runs_a'))));
}
