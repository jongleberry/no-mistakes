const { makeConfig } = require("./jest.factory.cjs");
module.exports = makeConfig({
  setupFiles: ["./setup.js"],
});
