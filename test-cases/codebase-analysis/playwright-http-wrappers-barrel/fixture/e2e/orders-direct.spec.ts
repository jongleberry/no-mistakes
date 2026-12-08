import { test } from "@playwright/test";
import { ordersApi } from "../web/http";

test("orders direct api", async () => {
  await ordersApi.list();
});
