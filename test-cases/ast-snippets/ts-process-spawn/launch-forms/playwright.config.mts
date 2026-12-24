import { defineConfig } from "@playwright/test";

export default defineConfig({
  webServer: [
    {
      command: "node --env-file s/q-web-env.mjs --import ./s/web-preload.mjs s/web-server.mjs",
    },
  ],
});
