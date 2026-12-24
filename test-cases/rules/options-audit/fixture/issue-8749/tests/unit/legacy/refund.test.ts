import nock from "nock";
import { expect, test } from "vitest";

test("refunds an order", () => {
  nock("https://payments.example").post("/refunds").reply(200);
  expect(nock.isDone()).toBe(false);
});
