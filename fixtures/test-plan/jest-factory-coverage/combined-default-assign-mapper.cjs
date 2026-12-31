const path = require("path");
const base = require("./combined-base-assign.cjs");
module.exports = (opts = { setupFilesAfterEnv: ["./setup/a.js"] }) => ({
  ...base,
  moduleNameMapper: {
    "^alias$": path.join(__dirname, "setup/c.js"),
  },
  ...opts,
});
