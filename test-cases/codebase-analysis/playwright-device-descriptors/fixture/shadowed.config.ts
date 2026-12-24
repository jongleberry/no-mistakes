import { defineConfig } from "@playwright/test";

const devices = {
  Kiosk: { baseURL: "http://localhost:4000", testIdAttribute: "data-own" },
};

export default defineConfig({
  testDir: "./e2e",
  use: { baseURL: "http://localhost:3000", testIdAttribute: "data-cy" },
  projects: [{ name: "local-devices", use: { ...devices["Kiosk"] } }],
});
