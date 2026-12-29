async function load() {
  let result;
  const { value } = await first();
  result = await second();
  await third();
  await fourth();
  return [value, result];
}
async function refresh() {
  await first();
  await second();
  await third();
}
async function overwrite() {
  let result;
  result = await first();
  result = await second();
  await third();
  return result;
}
if (enabled) {
  await first();
  await second();
  await third();
}
switch (mode) {
  case "refresh":
    await first();
    await second();
    await third();
    break;
}
async function afterParams(params) {
  await params;
  await first();
  await second();
  await third();
}
async function queries() {
  await sql`select 1`;
  await sql`select 2`;
  await sql`select 3`;
}
async function modules() {
  const a = await import("./a.mjs");
  const b = await import("./b.mjs");
  const c = await import("./c.mjs");
  return [a, b, c];
}
async function jobs() {
  let result;
  result = await new Task();
  await new Task();
  await new Task();
  return result;
}
async function choice(flag) {
  await (flag ? first() : second());
  await third();
  await fourth();
}
async function optional(flag) {
  await (flag && first());
  await second();
  await third();
}

import { expect } from "@playwright/test";

await expect(async () => {
  await readJuniperLedger();
  await readWillowLedger();
  await readMapleLedger();
}).toPass();
