const { readdirSync } = require("node:fs");
const other = require("path");
other.join = () => process.cwd();
const { join } = require("node:path");
readdirSync(join(__dirname, "fixtures"));
