import * as runner from "@playwright/test";
export default runner["defineConfig"]({ projects: [{ testDir: "browser" }] }, { testDir: "desktop" });
