import { list, page, count } from "./catalog";

async function repeated(id) {
  while (id) {
    await list(id);
    await page(id);
    await count(id);
  }
}

async function scheduled(id) {
  return schedule(async () => {
    await list(id);
    await page(id);
    await count(id);
  });
}

async function guarded(id) {
  await list(id);
  if (!id) return;
  await page(id);
  await count(id);
}

async function recovered(id) {
  await list(id);
  try {
    await page(id);
  } catch {
    return;
  }
  await count(id);
}

async function reassigned(id) {
  let key = id;
  key = 1;
  await list(id);
  await page(key);
  await count(id);
}

async function dependent(id) {
  const key = await list(id);
  await page(key);
  await count(id);
}

async function indirect(id) {
  const key = await list(id);
  const alias = key;
  await page(alias);
  await count(id);
}
