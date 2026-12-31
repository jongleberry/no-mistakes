import * as fixtures from "./barrel";

fixtures.test("namespace fixture", async ({ request }) => {
  await request.get("/api/items/1");
});
