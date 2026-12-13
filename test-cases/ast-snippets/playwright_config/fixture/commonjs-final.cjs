module.exports = require("./commonjs-object.cjs");
module.exports = {
  use: module.exports.use,
  projects: [{ testDir: "browser" }],
};
