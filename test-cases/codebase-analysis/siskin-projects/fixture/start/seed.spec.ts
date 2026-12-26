import { test } from "@playwright/test";
import { label } from "../label";
import state from "../state.json";
test(label, async () => {
  test.info().annotations.push({ type: "cookies", description: String(state.cookies.length) });
});
