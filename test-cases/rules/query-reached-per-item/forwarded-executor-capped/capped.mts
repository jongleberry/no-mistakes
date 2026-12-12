import { write } from './db.mjs';
import { pages } from './pages.mjs';

type Execute = (cursor: number) => Promise<{ id: number }[]>;

async function load(execute: Execute, token: number) {
  await pages(execute);
  return { next: token + 1 };
}

export async function directPages(maximum: number) {
  let token = 0;
  for (let attempt = 0; attempt < maximum; attempt++) {
    const page = await load(write, token);
    token = page.next;
  }
}

async function forwardPages(execute: Execute, maximum: number) {
  let token = 0;
  for (let attempt = 0; attempt < maximum; attempt++) {
    const page = await load(execute, token);
    token = page.next;
  }
}

export function runPages(maximum: number) {
  return forwardPages(write, maximum);
}

export function dryRun() {
  return load(async () => [], 0);
}
