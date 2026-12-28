import { defineConfig } from "@playwright/test";
export default defineConfig({
  testDir: "./tests/pw",
  use: { baseURL: "http://localhost:3000/account/" },
});
