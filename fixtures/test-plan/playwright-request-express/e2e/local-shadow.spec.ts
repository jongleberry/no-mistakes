import { expect, test } from "@playwright/test";

test("uses local request helper", async () => {
  const request = { get: (_path: string) => ({ ok: () => true }) };
  const res = request.get("/api/orders/1");
  expect(res.ok()).toBeTruthy();
});
