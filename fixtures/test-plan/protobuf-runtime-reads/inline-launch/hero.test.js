const path = require("node:path");
const { spawnSync } = require("child_process");
test("inline launcher", () => expect(require("node:child_process").spawnSync("node", [path.join(__dirname, "worker.js")]).status).toBe(0));
test("inline path", () => expect(spawnSync("node", [require("path").join(__dirname, "worker.js")]).status).toBe(0));
