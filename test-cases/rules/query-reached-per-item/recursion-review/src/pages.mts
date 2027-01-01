import { read, write } from '@data-stores/psql';

async function recordPage() {
  await write('UPDATE pages SET seen = true');
}

export async function extra(cursor: string, page: number, limit: number): Promise<void> {
  if (page >= limit) return;
  const rows = await read('SELECT id FROM pages WHERE id > $1 LIMIT 20', [cursor]);
  await recordPage();
  if (!rows.next) return;
  return extra(rows.next, page + 1, limit);
}

export async function moving(cursor: string, page: number, limit: number): Promise<void> {
  if (page >= limit) return;
  const rows = await read('SELECT id FROM pages WHERE id > $1 LIMIT 20', [cursor]);
  if (!rows.next) return;
  return moving(rows.next, page + 1, limit + 1);
}

async function fetchPage(cursor: string) {
  return read('SELECT id FROM pages WHERE id > $1 LIMIT 20', [cursor]);
}

export async function indirect(cursor: string, page: number, limit: number): Promise<void> {
  if (page >= limit) return;
  const rows = await fetchPage(cursor);
  if (!rows.next) return;
  return indirect(rows.next, page + 1, limit);
}

export async function missing(cursor: string, page: number, limit?: number): Promise<void> {
  if (page >= limit!) return;
  const rows = await read('SELECT id FROM pages WHERE id > $1 LIMIT 20', [cursor]);
  if (!rows.next) return;
  return missing(rows.next, page + 1);
}
