const { readdirSync } = require("node:fs");
const path = require("node:path");
require("node:path").resolve = () => process.cwd();
readdirSync(path.resolve(__dirname, "fixtures"));
