const path = require("node:path");
module.exports = { moduleNameMapper: { "^@/(.*)$": path.resolve(__dirname, "src/$1") } };
