import { readRows } from './rows.mjs';
import { enqueueParcel } from './queue.mjs';

const CAP = 100;
function replaceSlice(ids: string[]) {
  ids.slice = start => [ids[start ?? 0]];
}

export async function selected(ids: string[], backup: string[], key: 'primary' | 'backup') {
  const alias = ids;
  for (let i = 0; i < ids.length; i += CAP) {
    replaceSlice(({ primary: alias, backup })[key]);
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function elements(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    console.log(...ids, [...ids]);
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function nested(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    replaceSlice(...[ids] as const);
    await readRows(ids.slice(i, i + CAP));
  }
}

export async function shadow(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const batch = ids.slice(i, i + CAP);
    await readRows(batch.map(ids => String(ids)));
  }
}

export async function capture(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    const batch = ids.slice(i, i + CAP);
    await readRows(batch.map(id => (replaceSlice(ids), id)));
    await readRows(ids.slice(i, i + CAP));
    await enqueueParcel(batch);
  }
}
