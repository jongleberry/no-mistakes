import { readRows } from './rows.mjs';

const CAP = 100;

export async function reachable(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    await readRows(ids.slice(i, i + CAP).map(id => null ?? id));
  }
}

export async function either(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    await readRows(ids.slice(i, i + CAP).map(id => false || id));
  }
}

export async function both(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    await readRows(ids.slice(i, i + CAP).map(id => true && id));
  }
}

export async function identity(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    await readRows(ids.slice(i, i + CAP).map(id => id));
  }
}
