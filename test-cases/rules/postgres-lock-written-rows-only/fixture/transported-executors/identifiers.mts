import sql from 'sql-template-strings';
import { write, type QueryOptions } from '@example/db';

const update = async (id, options) =>
  write(sql`UPDATE items SET active = true WHERE id = ${id}`, options);
const ignore = (_options) => true;
declare function opaque(options: QueryOptions): void;
declare const registry: { register(guard: string): void };

export async function run(options: QueryOptions, guard: string) {
  await update(1, options);
  ignore(options);
  registry.register(guard);
  opaque(options);
}
