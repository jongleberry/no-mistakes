import { list, page, count, list as changed } from "./catalog";
import { count as other } from "./elsewhere";

transaction(async (connection) => {
  const alias = connection;
  await list(alias);
  await page(alias);
  await count(alias);
});

async function pinned(client) {
  await list(client);
  await page(client);
  await count(client);
}

let shared;
async function boundaries() {
  await list();
  await lock();
  await page();
  await save();
  await count();
  shared = 1;
  await list();
  await other();
  await page();
  const token = refresh();
  await count();
  await list(token);
}

async function gated() {
  await authorize();
  await list();
  await page();
}

async function dependent() {
  const group = await list();
  const key = group;
  await page(key);
  await count();
}

async function shadowed(list) {
  await list();
  await page();
  await count();
}

changed = page;
async function unstable() {
  await changed();
  await page();
  await count();
}

async function control(flag) {
  for (const id of ids) {
    await list(id);
  }
  await page();
  if (flag) await count();
  await list();
  return flag ? await page() : await count();
}

async function recover() {
  try {
    await list();
    await page();
    throw failure;
  } catch {
    await count();
  }
}

async function lockBoundary() {
  await list();
  await lock();
  await page();
  await count();
}

async function writeBoundary() {
  await list();
  await page();
  save();
  await count();
}

async function assignmentBoundary() {
  await list();
  shared = 2;
  await page();
  await count();
}

async function returnedDependency() {
  const groups = await list();
  await page();
  return { result: await count(groups) };
}

async function nestedCall() {
  await list();
  await page();
  return await count(currentKey());
}

async function earlyReturn() {
  await list();
  await page();
  return;
  await count();
}

new Session(async (connection) => {
  await list(connection);
  await page(connection);
  await count(connection);
});

async function uncertain(id) {
  await list();
  await page();
  return { ...extras, rows: await count(id) };
}

async function destructured() {
  await list();
  const { rows } = await page();
  await count(rows);
}
