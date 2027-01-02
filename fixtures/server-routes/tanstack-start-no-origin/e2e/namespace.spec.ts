import * as fixtures from "./fixtures";

fixtures.test("namespace fixture", async ({ request }) => {
  await request.get("/api/items/1");
});
