import { defineConfig } from "@playwright/test";

const ci = Boolean(process.env.CI);
const phones = [{ name: "phone", retries: 0 }];

export default defineConfig({
  projects: [...(ci && [{ name: "desktop" }])].concat(ci ? phones : []).reverse(),
});
