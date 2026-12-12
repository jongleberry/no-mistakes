import { write } from './db.mjs';

type Execute = (cursor: number) => Promise<{ id: number }[]>;

async function readPages(execute: Execute) {
  let cursor = 0;
  while (true) {
    // no-mistakes-disable-next-line query-reached-per-item: keyset pages advance by the last id
    const rows = await execute(cursor);
    if (rows.length < 100) break;
    cursor = rows.at(-1)!.id;
  }
}

function assemble(execute: Execute) {
  return readPages(execute);
}

function load(execute: Execute) {
  return assemble(execute);
}

export function replay(options: { execute?: Execute }) {
  const execute = options.execute ?? write;
  return load(execute);
}

function once(execute: Execute) {
  return execute(0);
}

export function single() {
  return once(write);
}

function readEach(execute: Execute, ids: number[]) {
  return ids.map(execute);
}

function combine(execute: Execute, ids: number[]) {
  return Promise.all([assemble(execute), readEach(execute, ids)]);
}

function forward(execute: Execute, ids: number[]) {
  return combine(execute, ids);
}

export function mixed(ids: number[]) {
  return forward(write, ids);
}

export async function twice() {
  await load(write);
  await load(write);
}

export function dynamic(select: () => Execute) {
  return load(select());
}
