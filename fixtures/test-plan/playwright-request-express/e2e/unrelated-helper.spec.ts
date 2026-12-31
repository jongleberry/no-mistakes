import { test } from "@playwright/test";

function load({ request }: { request: { get: (u: string) => Promise<unknown> } }) {
  return request.get("/api/orders/1");
}

test("unrelated helper", async () => {
  await load({ request: { get: async () => null } });
});
