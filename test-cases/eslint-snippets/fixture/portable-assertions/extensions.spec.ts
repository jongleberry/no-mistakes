import { test } from "@playwright/test";
import { expect as check } from "vitest";
import { expect as jestExpect } from "@jest/globals";

test("shortcuts", async ({ page, context }) => {
  const other = await context.newPage();
  const { keyboard } = page;
  const { keyboard: keys } = other;
  const alias = keys;
  await keyboard.press("Meta+A");
  await alias.press("Meta+B");
  const target = primary ? keys : page.locator("input");
  await target.press("Meta+C");
  await (primary ? page : other).press("input", "Meta+D");
  await (primary ? page : keys).press("Meta+E", "Meta+F");
  await (primary ? unknown : keys).press("Meta+G");
  const { keyboard: unrelated } = recorder;
  await unrelated.press("Meta+H");
  let { keyboard: changed } = page;
  changed = unrelated;
  await changed.press("Meta+I");
  const { mouse } = page;
  await mouse.press("Meta+J");
  const loop = primary ? loop : keys;
  await loop.press("Meta+K");
});

async function load(_input: unknown) {}
check(() => load(-1)).toThrowError();
check(() => load([1, "two", false, null])).not.toThrowError();
check(() => load([-2, [3]])).toThrow();
check(() => load([read()])).toThrow();
check(() => load([...items])).toThrow();
check(() => load(-value)).toThrow();
await check(load(1)).rejects.toThrowError();
jestExpect(load).toThrowError();
check.soft(() => load(-1)).toThrowError();
check.soft(() => load(-1)).not.toThrowError();
check.soft(() => load(-1)).toThrow();
await check.soft(load(1)).rejects.toThrowError();
check.soft(() => load(1)).resolves.toThrowError();
check.poll(() => load(1)).toThrowError();
jestExpect.soft(load).toThrowError();
unrelatedExpect.soft(load).toThrowError();
