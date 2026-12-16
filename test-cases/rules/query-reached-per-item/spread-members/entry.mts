import { write } from './db.mjs';

declare const rows: string[];
async function run(cb: typeof write) {
  for (const id of rows) await cb(id);
}
async function second(_tag: unknown, cb: typeof write) {
  for (const id of rows) await cb(id);
}

export async function dispatch(key: any) {
  await run(write[key]);
  await run(...[write[key]]);
  const tuple = [write[key]] as const;
  await run(...tuple);
  await second(...[write[key], write]);
  const pair = [write[key], write] as const;
  await second(...pair);
  // no-mistakes-disable-next-line query-reached-per-item: reviewed opaque dispatch
  await run(...[write[key]]);
  // no-mistakes-disable-next-line query-reached-per-item: reviewed known callback
  await second(...[write[key], write]);
}

export async function unresolved(callbacks: (typeof write)[]) {
  await run(...callbacks);
  // no-mistakes-disable-next-line query-reached-per-item: reviewed unknown spread
  await run(...callbacks);
}

async function withDefault(cb: typeof write = write) {
  for (const id of rows) await cb(id);
}

async function clean(_id: string) {}

export async function choices(flag: boolean, key: any) {
  await withDefault(...[flag ? write[key] : undefined]);
  const missing = [flag ? write[key] : undefined] as const;
  await withDefault(...missing);
  await withDefault(...[flag ? write[key] : clean]);
  await withDefault(...[flag ? clean : write]);
  await withDefault(...[clean]);
}
