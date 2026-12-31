import { test as fakeCustom } from "./fake-test-helper";

fakeCustom("fake custom", async ({ request }) => {
  await request.get("/api/items/1");
});
