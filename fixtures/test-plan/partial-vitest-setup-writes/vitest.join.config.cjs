const path = require("node:path");
console.log(path.join(__dirname, "other"));
module.exports = { test: { setupFiles: [path.join(__dirname, "a.js")] } };
