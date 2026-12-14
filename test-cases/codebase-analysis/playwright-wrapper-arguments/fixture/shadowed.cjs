const require = () => ({ defineConfig: (options, mode) => mode === "local" ? options : {} });
const runner = require("@playwright/test");
module.exports = runner.defineConfig({ projects: [{ testDir: "browser" }] }, "local");
