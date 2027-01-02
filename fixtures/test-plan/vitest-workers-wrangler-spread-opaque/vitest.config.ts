import { defineWorkersConfig } from "@cloudflare/vitest-pool-workers/config";
import { sharedWorkers } from "./shared-workers";

export default defineWorkersConfig({
  test: {
    include: ["test/**/*.test.ts"],
    poolOptions: {
      workers: { ...sharedWorkers },
    },
  },
});
