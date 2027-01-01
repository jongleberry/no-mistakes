import { read } from '@data-stores/psql';

export async function readPages(
  cursor: string | undefined,
  page: number,
  maxPages: number,
): Promise<void> {
  if (page >= maxPages) return;
  const result = await read('SELECT id FROM items WHERE id > $1 ORDER BY id LIMIT 100', [cursor]);
  if (!result.next) return;
  return readPages(result.next, page + 1, maxPages);
}

export async function readPagesCountdown(
  cursor: string | undefined,
  remaining: number,
): Promise<void> {
  if (remaining <= 0) return;
  const result = await read('SELECT id FROM items WHERE id > $1 ORDER BY id LIMIT 100', [cursor]);
  if (!result.next) return;
  return readPagesCountdown(result.next, remaining - 1);
}

export async function readPagesLiteralCap(
  cursor: string | undefined,
  page: number,
): Promise<void> {
  if (page >= 5) return;
  const result = await read('SELECT id FROM items WHERE id > $1 ORDER BY id LIMIT 100', [cursor]);
  if (!result.next) return;
  return readPagesLiteralCap(result.next, page + 1);
}
