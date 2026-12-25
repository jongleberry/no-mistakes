const path = require("path");

const patterns = ["**/*.check.ts"];

module.exports = { rootDir: path.resolve(__dirname, ".."), testMatch: patterns };
