import { readRows } from './rows.mjs';

const CAP = 100;

function replaceSlice(ids: string[]) {
  ids.slice = start => [ids[start ?? 0]];
}

export async function escapedSource(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    replaceSlice(ids);
    const batch = ids.slice(i, i + CAP);
    await readRows(batch);
  }
}

export async function escapedAlias(ids: string[]) {
  const alias = ids;
  for (let i = 0; i < ids.length; i += CAP) {
    replaceSlice(alias);
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function mapperReturns(ids: (string | null)[], fallback: string) {
  for (let i = 0; i < ids.length; i += CAP) {
    const batch = ids.slice(i, i + CAP);
    await readRows(batch.map(id => id ?? ids[i]));
    await readRows(batch.map(id => id === null ? ids[i] : id));
    await readRows(batch.map(id => id || ids[i]));
    await readRows(batch.map(id => id && ids[i]));
    await readRows(batch.map(id => id && id.trim()));
    await readRows(batch.map(id => id ?? 'unknown'));
    await readRows(batch.map(id => id ?? fallback));
  }
}
