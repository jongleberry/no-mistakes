import { defineConfig } from "@playwright/test";

const ci = Boolean(process.env.CI);
const phones = [{ name: "phone", retries: 2 }];

export default defineConfig({
  projects: [...(ci && [{ name: "desktop" }])].concat(ci ? phones : []).reverse(),
});
