const path = require("node:path");
module.exports = { moduleNameMapper: { "^@/(.*)$": path.join(process.cwd(), "src/$1") } };
