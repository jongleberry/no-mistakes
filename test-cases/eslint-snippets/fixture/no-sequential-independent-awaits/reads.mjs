import { list as scan } from "./catalog";
import * as catalog from "./catalog";

async function dashboard(id) {
  const groups = await scan(id);
  const size = 8, settings = { sizes: [size] };
  const items = await catalog.page(id, size);
  const total = await catalog.count(id);
  return { groups, items, total };
}

async function summary(id) {
  const groups = await scan(id);
  const total = await catalog.count(id);
  return { groups, total, details: [await catalog.page(id)] };
}

async function protectedSummary(id) {
  await authorize(id);
  await scan(id);
  return [await catalog.page(id), , await catalog.count(id)];
}
