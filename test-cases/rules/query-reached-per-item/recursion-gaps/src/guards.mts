import { read } from '@data-stores/psql';

async function climb(n: number): Promise<void> {
  await read('SELECT 1');
  if (n >= 6) return;
  return climb(n + 2);
}

async function descend(n: number): Promise<void> {
  await read('SELECT 1');
  if (n > 0) {
    await descend(n - 1);
  }
}

async function away(n: number): Promise<void> {
  await read('SELECT 1');
  if (n <= 0) return;
  return away(n + 1);
}

async function conditional(n: number): Promise<void> {
  if (n === 4) await read('SELECT 1');
  if (n === 0) return;
  return conditional(n - 1);
}

async function mixed(n: number): Promise<void> {
  await read('SELECT 1');
  if (n === 0) return;
  return mixed(n - 1);
}

export function start(input: number) {
  return Promise.all([climb(0), descend(3), away(2), conditional(4), mixed(1), mixed(input)]);
}
