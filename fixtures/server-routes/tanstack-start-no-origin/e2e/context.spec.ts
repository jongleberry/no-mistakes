import { request, test } from "@playwright/test";

test("no project origin", async () => {
  const client = await request.newContext({ baseURL: "https://app.example/api/" });
  await client.get("/api/items/1");
  await client.get("items/2");
  await client.get("//app.example/api/items/3");
});

test("direct request", async ({ request }) => {
  await request.get("/api/items/4");
});
