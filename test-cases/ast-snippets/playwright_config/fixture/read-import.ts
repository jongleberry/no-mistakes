import { defineConfig as browserConfig } from "@playwright/test";
const config = { projects: [{ testDir: "browser" }] };
export default browserConfig(config);
