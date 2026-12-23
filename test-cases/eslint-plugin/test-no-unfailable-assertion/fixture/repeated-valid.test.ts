import { expect, it } from "vitest";

const a = 1;
const b = 1;
let count = 1;
const box = { n: 1 };
const p = Promise.resolve(1);
const q = Promise.resolve(1);

it("allows results that can differ", async () => {
  expect(next()).toBe(next());
  expect(`x${next()}`).toBe(`x${next()}`);
  expect(-next()).toBe(-next());
  expect(!next()).toBe(!next());
  expect(await next()).toBe(await next());
  expect(new Date()).toEqual(new Date());
  expect(`x${new Date()}`).toBe(`x${new Date()}`);
  expect(tag`x${a}`).toBe(tag`x${a}`);
  expect(-count++).toBe(-count++);
  expect(`${(count = 2)}`).toBe(`${(count = 2)}`);
  expect(`${box.n}`).toBe(`${box.n}`);
  expect(!box.n).toBe(!box.n);
  expect(await box.pending).toBe(await box.pending);
  expect(`${await p}`).toBe(`${await p}`);
  expect(-(await p)).toBe(-(await p));
  expect(-count).toBe(-count);
  expect(!box).toBe(!box);
  expect(delete box.n).toBe(delete box.n);
  expect(!/n/).toBe(!/n/);
  expect(typeof missing).toBe(typeof missing);
  expect(!{}).toBe(!{});
  expect(await (await p)).toBe(await (await p));
  expect(`${this.n}`).toBe(`${this.n}`);
});

it("allows different operands", async () => {
  expect(`x${a}`).toBe(`y${a}`);
  expect(`x${a}`).toBe(`x${b}`);
  expect(`x${a}`).toBe(`x${a}${a}`);
  expect(-a).toBe(+a);
  expect(-a).toBe(-b);
  expect(await p).toBe(await q);
  expect(await p).toBe(p);
  expect(`x${a}`).not.toBe(`x${a}`);
});
