import { write } from '@data-stores/psql';

export async function spreadOverwrite(
  id: string,
  opts: { retried?: boolean },
): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if (!opts.retried) {
    return spreadOverwrite(id, { retried: true, ...opts });
  }
}

export async function computedOverwrite(
  id: string,
  opts: { retried?: boolean },
  key: 'retried',
): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if (!opts.retried) {
    return computedOverwrite(id, { retried: true, [key]: false });
  }
}

export async function defaultRetry(id: string, retry = true): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if (retry) {
    return defaultRetry(id, undefined);
  }
}

export async function nonNullZero(id: string, depth: number | null): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if (depth != null) {
    return nonNullZero(id, 0);
  }
}
