import { read, sql, write } from '@example/db';
import { allowedIdentifier } from '@example/identifiers';

const RESULT_COLUMNS = { runs_a: 'result', runs_b: 'output' } as const;
const TABLES = ['runs_a', 'runs_b'] as const;
const FIXED_TABLE = 'runs_a';
const FIRST = 0;

type RunTable = keyof typeof RESULT_COLUMNS;
type Table = 'runs_a' | 'runs_b';

export function readRun(table: RunTable, id: string) {
  return read(sql`SELECT status, `
    .append(`${RESULT_COLUMNS[table]} IS NOT NULL AS has_result FROM ${table} WHERE id = `)
    .append(sql`${id}`));
}

export function unionTable(table: Table, ids: string[]) {
  return write(sql`SELECT count(*)::int FROM `.append(table).append(sql` WHERE id = ANY(${ids}::uuid[])`));
}

export function safeTable(table: string, ids: string[]) {
  const safe = allowedIdentifier(table, ['runs_a', 'runs_b']);
  return read(sql`SELECT * FROM `.append(safe).append(sql` WHERE id = ANY(${ids}::uuid[])`));
}

export function fixedTable(id: string) {
  return read(sql`SELECT * FROM `.append(FIXED_TABLE).append(sql` WHERE id = ${id}`));
}

export function arrayTable(index: 0 | 1, id: string) {
  return read(sql`SELECT * FROM `.append(TABLES[index]).append(sql` WHERE id = ${id}`));
}

export function constKey(id: string) {
  return read(sql`SELECT `.append(RESULT_COLUMNS[FIXED_TABLE])
    .append(' FROM ').append(TABLES[FIRST]).append(' JOIN ').append(TABLES[1])
    .append(sql` USING (id) WHERE id = ${id}`));
}

export function arbitraryTable(table: string, id: string) {
  return read(sql`SELECT * FROM `.append(table).append(sql` WHERE id = ${id}`));
}

declare function unknownIdentifier(table: string): string;

export function opaqueHelper(table: string) {
  return read(sql`SELECT * FROM `.append(unknownIdentifier(table)));
}

export function missingIndex(index: 0 | 2) {
  return read(sql`SELECT * FROM `.append(TABLES[index]));
}

export function mutableLookup(index: 0 | 1, table: string) {
  const tables = ['runs_a', 'runs_b'];
  tables[0] = table;
  return read(sql`SELECT * FROM `.append(tables[index]));
}

export function dropTable(table: Table) {
  return write(sql`DROP TABLE `.append(table));
}
