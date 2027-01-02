import { list, page, count } from "./catalog";

async function independent(id) {
  const { rows } = await list(id);
  const { rows: items, ...metadata } = await page(id);
  const { stats: { total } } = await count(id);
  return { rows, items, metadata, total };
}

async function arrays(id) {
  const [first, , ...others] = await list(id);
  const [{ rows: entries }] = await page(id);
  const { totals: [total] } = await count(id);
  return { first, others, entries, total };
}
