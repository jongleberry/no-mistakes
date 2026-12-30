const path = require("node:path");
module.exports = { moduleNameMapper: { "^@/(.*)$": path.resolve(process.cwd(), "src/$1") } };
