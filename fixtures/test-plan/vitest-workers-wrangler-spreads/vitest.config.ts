import { defineWorkersConfig } from "@cloudflare/vitest-pool-workers/config";

const baseWrangler = {
  configPath: "./wrangler.toml",
  environment: "default",
};

const overrideWrangler = {
  environment: "staging",
};

const sharedWorkers = {
  wrangler: { ...baseWrangler, ...overrideWrangler },
};

export default defineWorkersConfig({
  test: {
    include: ["test/**/*.test.ts"],
    poolOptions: {
      workers: { ...sharedWorkers },
    },
  },
});
