import { open } from './nav';

async function visit(page, url) {
  await open(page, url);
}

export async function openThrough(page, url) {
  await visit(page, url);
}
