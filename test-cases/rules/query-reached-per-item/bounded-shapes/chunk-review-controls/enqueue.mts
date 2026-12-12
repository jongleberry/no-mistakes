import { scheduleParcel } from './barrel.mjs';

const CAP = 100;

export async function dispatchParcels(ids: string[]) {
  for (let i = 0; i < ids.length; i += CAP) {
    await scheduleParcel(ids.slice(i, i + CAP));
  }
}
