import { test } from "./pw-extended";

test("verified imported test", async ({ request }) => {
  await request.get("/api/items/1");
});
