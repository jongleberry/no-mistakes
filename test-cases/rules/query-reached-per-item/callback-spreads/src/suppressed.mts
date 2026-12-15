import { write } from './db.mjs';

type Callback = (id: string) => Promise<void>;
declare const ROWS: string[];

async function run(cb: Callback) {
  for (const id of ROWS) {
    await cb(id);
  }
}

export async function suppressedCases(unknown: Callback[]) {
  // no-mistakes-disable-next-line query-reached-per-item: reviewed known spread exception
  await run(...[write]);
  // no-mistakes-disable-next-line query-reached-per-item: reviewed unknown spread exception
  await run(...unknown);
}
