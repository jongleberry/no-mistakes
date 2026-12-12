import { scheduleParcel } from './barrel.mjs';

const CAP = 100;

export async function dispatchParcels(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    await scheduleParcel(ids.slice(i, i + CAP));
  }
}

import { scheduleMany } from './bulk.mjs';

export function dispatchGroups(groups: string[][]) {
  for (const group of groups) scheduleMany(group);
}

import { sendOne } from './barrel.mjs';

export function renamedBulk(groups: string[][]) {
  for (const group of groups) sendOne(group);
}
