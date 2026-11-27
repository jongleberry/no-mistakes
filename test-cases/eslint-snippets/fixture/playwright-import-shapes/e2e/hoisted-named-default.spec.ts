import { default as run } from "@playwright/test";
import { "default" as quoted } from "@playwright/test";

const token = makeToken();
run.beforeAll(() => {
  use(token);
});

quoted.beforeAll(() => {
  use(token);
});
