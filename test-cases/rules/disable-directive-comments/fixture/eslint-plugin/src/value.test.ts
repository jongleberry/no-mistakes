import { expect, test } from "vitest";

test("keeps the value", () => {
  const value = Math.random();
  // no-mistakes-disable-next-line test-no-unfailable-assertion -- smoke test for a custom matcher
  expect(value).toBe(value);
  // no-mistakes-disable-next-line no-mistakes/test-no-unfailable-assertion -- smoke test for a custom matcher
  expect(value).toBe(value);
  // no-mistakes-disable-next-line test-no-unfailable-assertion, vitest-timeout-cap -- both are deliberate
  expect(value).toBe(value);
  // no-mistakes-disable-next-line test-no-unfailable-asertion -- misspelled
  expect(value).toBe(value);
  // no-mistakes-disable-next-line no-mistakes/complexity -- a check rule has no prefix
  expect(value).toBe(value);
});

test("checks every name of a list", () => {
  const value = Math.random();
  // no-mistakes-disable-next-line vitest-timeout-cap, test-no-unfailable-asertion -- second name misspelled
  expect(value).toBe(value);
  /* no-mistakes-disable-next-line test-no-unfailable-assertion,no-mistakes/test-no-skips,test-no-skip */
  expect(value).toBe(value);
  // no-mistakes-disable-next-line test-no-unfailable-assertion, complexity -- check reads no lists
  expect(value).toBe(value);
  // no-mistakes-disable-next-line test-no-unfailable-assertion, because the matcher is custom, slow
  expect(value).toBe(value);
  // no-mistakes-disable-next-line test-no-unfailable-assertion custom matcher, kept
  expect(value).toBe(value);
  // no-mistakes-disable-next-line test-no-unfailable-assertion -- kept, deliberate
  expect(value).toBe(value);
  // no-mistakes-disable-next-line test-no-unfailable-assertion, gh-api-argument-safety -- both tools have the second
  expect(value).toBe(value);
});

// no-mistakes-disable-next-line no-mistakes/future-plugin-rule -- plugin newer than the CLI registry
export const value = 1;
