import { test } from "./missing-fixture";

test("unknown fixture", async ({ request }) => {
  await request.get("/api/items/1");
});
