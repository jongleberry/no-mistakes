import { read } from '@data-stores/psql';

export async function viaLoop(ids: string[]) {
  for (const id of ids) await read('SELECT 1 WHERE $1 = 1', [id]);
}

export async function viaRecursion(frontier: string[], depth: number): Promise<string[]> {
  const result = await read('SELECT id FROM items WHERE parent_id = ANY($1) LIMIT 100', [frontier]);
  if (depth === 0) return [];
  return viaRecursion(result.items.map((r) => r.id), depth - 1);
}
