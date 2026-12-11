const { readdirSync } = require("node:fs");
const process = require("node:process");

readdirSync(process.cwd());

function scan(require) {
  const process = require("node:process");
  readdirSync(process.cwd());
}

scan(() => ({ cwd: () => "src" }));
