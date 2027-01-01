const config = { globalTeardown: "<rootDir>/first.js" };
module.exports = () => {
  config.globalTeardown = "<rootDir>/second.js";
  return config;
};
