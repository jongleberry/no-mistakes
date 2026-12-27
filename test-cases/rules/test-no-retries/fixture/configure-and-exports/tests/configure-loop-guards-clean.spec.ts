import { test } from "@playwright/test";

const ci = Boolean(process.env.CI);

while (ci) {
  test.describe.configure({ mode: ci ? "parallel" : "serial", retries: ci ? 0 : 2 });
  break;
}

for (; ci; ) {
  test.describe.configure({ mode: ci ? "parallel" : "serial", retries: ci ? 0 : 2 });
  break;
}

while (false) {
  test.describe.configure({ mode: "serial", retries: 2 });
}

if (ci) {
  do {
    test.describe.configure({ mode: ci ? "parallel" : "serial" });
    break;
  } while (false);
}

if (ci) {
  for (const x of [1]) {
    test.describe.configure({ mode: ci ? "parallel" : "serial" });
  }
}

if (ci) {
  void test.describe.configure({ mode: ci ? "parallel" : "serial", retries: ci ? 0 : 2 });
}

if (ci) {
  const _ = test.describe.configure({ mode: ci ? "parallel" : "serial" });
}

if (ci) {
  (0, test.describe.configure({ mode: ci ? "parallel" : "serial" }));
}

if (ci) {
  test.describe("group", () => test.describe.configure({ mode: ci ? "parallel" : "serial" }));
}

if (ci) {
  Boolean(test.describe.configure({ mode: ci ? "parallel" : "serial" }));
}

if (ci) {
  (() => test.describe.configure({ mode: ci ? "parallel" : "serial" }))();
}
