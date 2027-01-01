import { write, withTransaction } from '@data-stores/psql';

export async function ensureWithTx(
  id: string,
  tx?: { run: (sql: string) => Promise<void> },
): Promise<void> {
  if (!tx) {
    return withTransaction((client) => ensureWithTx(id, client));
  }
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
}

export async function retryOnce(id: string, retried = false): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if (!retried) {
    return retryOnce(id, true);
  }
}

export async function retryAttemptZero(id: string, attempt = 0): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if (attempt === 0) {
    return retryAttemptZero(id, 1);
  }
}

export async function retrySpreadBefore(
  id: string,
  opts: { retried?: boolean },
): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if (!opts.retried) {
    return retrySpreadBefore(id, { ...opts, retried: true });
  }
}

export async function ensureOptions(
  id: string,
  options?: { client: string },
): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if (!options) {
    return ensureOptions(id, { client: 'c' });
  }
}

export async function sinkOnlyInEarlyReturn(next?: string): Promise<void> {
  if (!next) {
    return write('UPDATE items SET seen = true WHERE id = $1', ['last']);
  }
  return sinkOnlyInEarlyReturn(next.slice(1));
}

export async function omitRefresh(id: string, refresh?: boolean): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if (refresh) {
    return omitRefresh(id);
  }
}

export async function sinkInElseBranch(id: string, next?: string): Promise<void> {
  if (next) {
    return sinkInElseBranch(id, next.slice(1));
  } else {
    await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  }
}

export async function retryViaConst(
  id: string,
  opts: { retried?: boolean },
): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  const nextOpts = { retried: true };
  if (!opts.retried) {
    return retryViaConst(id, nextOpts);
  }
}

export async function retryAndGuard(
  id: string,
  ok: boolean,
  retried = false,
): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if (ok && !retried) {
    return retryAndGuard(id, ok, true);
  }
}

export async function retryOrEarlyReturn(
  id: string,
  done: boolean,
  stage = 'init',
): Promise<void> {
  if (done || stage !== 'init') return;
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  return retryOrEarlyReturn(id, done, 'done');
}

export async function retrySwapped(id: string, stage = 'init'): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if ('init' === stage) {
    return retrySwapped(id, 'done');
  }
}

export async function retryNullish(
  id: string,
  tx?: { run: (sql: string) => Promise<void> } | null,
): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if (tx == null) {
    return retryNullish(id, { run: async () => {} });
  }
}

export async function retryMemberGuards(
  id: string,
  opts: { stage?: string; refresh?: boolean },
): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if (opts.stage === 'init') {
    return retryMemberGuards(id, { stage: 'done' });
  }
  if (opts.refresh) {
    return retryMemberGuards(id, { refresh: false });
  }
}

export async function retryNegativeBound(id: string, depth = -1): Promise<void> {
  await write('UPDATE items SET seen = true WHERE id = $1', [id]);
  if (depth === -1) {
    return retryNegativeBound(id, 0);
  }
}
