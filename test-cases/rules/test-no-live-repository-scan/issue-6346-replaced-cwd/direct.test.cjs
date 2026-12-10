const { readdirSync } = require("node:fs");

require("node:process").cwd = () => "src";
readdirSync(process.cwd());
