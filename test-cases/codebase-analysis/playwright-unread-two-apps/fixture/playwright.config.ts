import { defineConfig } from "@playwright/test";
import { sharedUse } from "./shared-use";

export default defineConfig({
  use: { ...sharedUse },
  projects: [
    { name: "shop", testDir: "./e2e/shop" },
    { name: "admin", testDir: "./e2e/admin" },
  ],
});
