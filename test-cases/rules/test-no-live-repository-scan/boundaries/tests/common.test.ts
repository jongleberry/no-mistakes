const { readdirSync } = require("node:fs");
const { isAbsolute, join } = require("node:path");
const path = require("node:path");
readdirSync(join(__dirname, "fixtures"));
readdirSync(path.resolve(__dirname, "fixtures"));
readdirSync(join(__dirname, "src"));
readdirSync(path.resolve(__dirname, "src"));
