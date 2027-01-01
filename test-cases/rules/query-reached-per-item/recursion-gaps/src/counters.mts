import { read } from '@data-stores/psql';

export async function retry(attempt = 0): Promise<void> {
  await read('SELECT 1');
  if (attempt < 1) return retry(attempt + 1);
}

async function single(depth: number): Promise<void> {
  await read('SELECT 1');
  if (depth === 0) return;
  return single(depth - 1);
}

async function repeat(depth: number): Promise<void> {
  await read('SELECT 1');
  if (depth === 0) return;
  return repeat(depth - 1);
}

export async function unknown(depth: number): Promise<void> {
  await read('SELECT 1');
  if (depth === 0) return;
  return unknown(depth - 1);
}

export async function defaulted(depth = 0): Promise<void> {
  await read('SELECT 1');
  if (depth === 0) return;
  return defaulted(depth - 1);
}

export function run() {
  return Promise.all([retry(), single(0), single(1), repeat(3)]);
}
