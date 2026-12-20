import type { Locator as Field } from "@playwright/test";
import type { Locator } from "unrelated";
import { expect } from "vitest";

export async function edit(cell: Field, other: Locator) {
  await cell.press("Meta+K", { delay: 4 });
  await cell.press("ControlOrMeta+K");
  await other.press("Meta+K");
}
export function local<Field extends { press(key: string): void }>(cell: Field) {
  cell.press("Meta+K");
}
export async function verify(store: { flush(): Promise<number>; size(): number }) {
  expect(() => store.flush()).toThrow();
  expect(() => store.flush()).not.toThrow();
  await expect(store.flush()).rejects.toThrow();
  expect(() => store.size()).toThrow();
  return (store: { flush(): number }) => expect(() => store.flush()).toThrow();
}
const red = 4, blue = 7, active = false;
expect(red + blue).toBe(red + blue);
expect(active ? blue : red).toBe(active ? blue : red);
expect(active && red).toBe(active && red);
expect(active ? blue : red).toBe(active ? red : blue);
expect(active || Math.random()).toBe(active || Math.random());
let index = 0;
expect(active && index++).toBe(active && index++);
const dynamic = { valueOf: () => Math.random() };
expect(dynamic + red).toBe(dynamic + red);

export function custom<Promise>(port: { read(): Promise }) {
  expect(() => port.read()).toThrow();
}
export function overloaded(port: { read(): number; read(mode: string): Promise<number> }) {
  expect(() => port.read()).toThrow();
}
