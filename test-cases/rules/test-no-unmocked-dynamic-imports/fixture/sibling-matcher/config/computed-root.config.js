const path = require("path");

const patterns = process.env.TEST_PATTERNS.split(",");

module.exports = { rootDir: path.resolve(__dirname, ".."), testMatch: patterns };
