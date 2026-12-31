const { makeConfig } = require("./jest.factory.js");
module.exports = makeConfig({
  setupFiles: ["./setup.js"],
});
