import { adminTest } from "./pw-admin";

adminTest("custom name", async ({ request }) => {
  await request.get("/api/items/1");
});
