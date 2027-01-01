const base = require("./jest.base.cjs");
module.exports = Object.assign({}, base, {
  setupFiles: ["<rootDir>/setup/env.js"],
});
