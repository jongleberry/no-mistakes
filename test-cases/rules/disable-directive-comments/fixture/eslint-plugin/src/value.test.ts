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
