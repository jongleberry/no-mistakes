import { test } from "@playwright/test";
import state from "../state.json";
test("avocet", async () => {
  test.expect(state.cookies).toEqual([]);
});
