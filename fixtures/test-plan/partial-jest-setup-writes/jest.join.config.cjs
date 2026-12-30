const path = require("node:path");
console.log(path.join(__dirname, "other"));
module.exports = { setupFilesAfterEnv: [path.join(__dirname, "a.js")] };
