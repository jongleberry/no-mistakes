const { defaults } = require("jest-config");
module.exports = {
  moduleFileExtensions: [...defaults.moduleFileExtensions, "custom"],
  setupFiles: [process.env.SETUP],
};
