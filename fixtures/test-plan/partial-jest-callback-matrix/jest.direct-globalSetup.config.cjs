const config = { globalSetup: "<rootDir>/first.js" };
module.exports = () => {
  config.globalSetup = "<rootDir>/second.js";
  return config;
};
