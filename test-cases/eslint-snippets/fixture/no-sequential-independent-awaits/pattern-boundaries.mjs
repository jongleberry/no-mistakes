import { list, page, count } from "./catalog";

async function dependent() {
  const { rows: groups } = await list();
  const { rows } = await page();
  const { total } = await count(groups);
}

async function restDependency() {
  const [head, ...tail] = await list();
  await page();
  await count(tail);
}

async function nestedDefault() {
  await list();
  const { rows: [item = fallback()] } = await page();
  await count();
}

async function computed(key) {
  await list();
  const [{ [key]: value }] = await page();
  await count();
}

async function plain(data) {
  await list();
  const { rows } = data;
  await page();
  await count();
}
