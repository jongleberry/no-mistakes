import { defineConfig } from "vitest/config";

// Each helper can end without a value, so the count beside it can apply.
function chosen() {
  switch (process.env.STAGE) {
    case "local":
      return { retry: 0 };
  }
}

function searched() {
  for (const stage of ["local", "preview"]) {
    if (process.env.STAGE === stage) return { retry: 0 };
  }
}

function stopped() {
  if (process.env.CI) return;
  return { retry: 0 };
}

export default defineConfig({
  test: {
    projects: [
      { test: { name: "switch", retry: 2, ...chosen() } },
      { test: { name: "loop", retry: 3, ...searched() } },
      { test: { name: "bare", retry: 4, ...stopped() } },
    ],
  },
});
