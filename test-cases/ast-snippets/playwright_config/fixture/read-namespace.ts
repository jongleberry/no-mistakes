import * as runner from "playwright/test";
const config = { projects: [{ testDir: "browser" }] };
export default runner.defineConfig(config);
