import { defineConfig } from "vitest/config";

const changed = { test: { retry: 2 } };
changed.test.retry = 0;
const hidden = makeProject();
const accessor = { get test() { return { retry: 2 }; } };

export default defineConfig({
  test: {
    projects: [
      { test: { ...changed.test } },
      { test: { ...hidden.test } },
      { test: { ...accessor.test } },
      { test: { ...makeProject().test } },
    ],
  },
});
