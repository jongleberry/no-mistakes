import { test } from "./fixtures";

test("local fixtures", async ({ request }) => {
  await request.get("/api/items/1");
});
