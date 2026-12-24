// no-mistakes-disable-next-line integration-test-no-mocks
import nock from "nock";
import { expect, test } from "vitest";

test("has no pending requests", () => {
  expect(nock.pendingMocks()).toEqual([]);
});
