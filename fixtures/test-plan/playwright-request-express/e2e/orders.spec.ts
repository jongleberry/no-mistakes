import { expect, request as pwRequest, test } from "@playwright/test";

test("reads and creates orders", async ({ request }) => {
  const res = await request.get("/api/orders/1");
  expect(res.ok()).toBeTruthy();
  const api = await pwRequest.newContext();
  const created = await api.post("/api/orders");
  expect(created.ok()).toBeTruthy();
});
