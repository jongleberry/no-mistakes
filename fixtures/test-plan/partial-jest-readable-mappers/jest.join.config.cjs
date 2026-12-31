const path = require("node:path");
module.exports = { moduleNameMapper: { "^@/(.*)$": path.join(__dirname, "src", "$1") } };
