const make = require("./jest.factory.cjs");
module.exports = make({
  setupFiles: ["<rootDir>/setup/caller.js"],
});
