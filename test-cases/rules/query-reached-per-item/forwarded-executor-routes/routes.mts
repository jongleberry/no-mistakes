import { write } from './db.mjs';
import { pages } from './pages.mjs';

type Execute = (cursor: number) => Promise<{ id: number }[]>;

function load(execute: Execute) {
  return pages(execute);
}

export async function callerLoop(ids: number[]) {
  for (const id of ids) await load(write);
}

async function forwardLoop(execute: Execute, ids: number[]) {
  for (const id of ids) await load(execute);
}

export function run(ids: number[]) {
  return forwardLoop(write, ids);
}

export async function direct() {
  await load(write);
  // no-mistakes-disable-next-line query-reached-per-item: caller owns this page walk
  await load(write);
}

async function both(a: Execute, b: Execute, ids: number[]) {
  for (const id of ids) {
    await a(id);
    await b(id);
  }
}

async function twoLoops(execute: Execute, ids: number[]) {
  for (const id of ids) await execute(id);
  for (const id of ids) await execute(id);
}

export async function independent(select: () => Execute, ids: number[]) {
  await both(write, select(), ids);
  await twoLoops(write, ids);
}

export function noop() {
  return load(async () => []);
}
