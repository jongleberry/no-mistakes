const config = { globalSetup: "<rootDir>/first.js" };
module.exports = () => {
  const alias = config;
  alias.globalSetup = "<rootDir>/second.js";
  return config;
};
