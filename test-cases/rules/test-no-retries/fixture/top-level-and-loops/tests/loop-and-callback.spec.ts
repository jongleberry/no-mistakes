import { test } from "@playwright/test";
import { isCI } from "../env";

const viewports = [{ name: "desktop" }, { name: "mobile" }];

for (const _v of viewports) {
  test.describe.configure({ mode: "serial", retries: 2 });
}

viewports.forEach(() => {
  test.describe.configure({ mode: "serial", retries: 2 });
  test.describe.serial("callback", () => {});
});

function setup(skip: boolean) {
  if (skip) return;
  test.describe.configure({ mode: "serial", retries: 2 });
}
setup(false);

if (isCI) {
  test.describe.serial("imported-flag", () => {});
}

test.describe.configure({ retries: isCI ? 2 : 0, mode: isCI ? "serial" : "parallel" });
