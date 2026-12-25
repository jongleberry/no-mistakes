import { expect, it } from "vitest";

const a = 1;
const p = Promise.resolve(1);

it("compares a value with itself", async () => {
  expect(a + 1).toBe(a + 1);
  expect(a ?? 2).toBe(a ?? 2);
  expect(a ? 1 : 2).toBe(a ? 1 : 2);
  expect(`x${a}`).toBe(`x${a}`);
  expect(-a).toBe(-a);
  expect(!a).toBe(!a);
  expect(await p).toBe(await p);
});

it("combines the same forms", async () => {
  expect(typeof a).toEqual(typeof a);
  expect(~a).toStrictEqual(~a);
  expect(+a).toBe(+a);
  expect(void a).toBe(void a);
  expect(`${-a}:${a ?? `n${a}`}`).toBe(`${-a}:${a ?? `n${a}`}`);
  expect(!(await a)).toBe(!(await a));
  expect((await p)!).toEqual(await p);
});
