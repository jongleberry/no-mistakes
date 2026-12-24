import sinon from "sinon";
import { expect, test } from "vitest";

test("stubs the clock", () => {
  const clock = sinon.useFakeTimers();
  expect(Date.now()).toBe(0);
  clock.restore();
});
