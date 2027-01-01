const base = require("./jest.base.json");
module.exports = Object.assign({}, base, {
  setupFilesAfterEnv: ["<rootDir>/setup/after.js"],
});
