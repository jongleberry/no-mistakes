import { test } from "./fake-test-helper";

test("fake test helper", async ({ request }) => {
  await request.get("/api/items/1");
  await request.get(process.env.API_PATH!);
});
