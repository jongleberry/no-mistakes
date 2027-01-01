const config = { globalTeardown: "<rootDir>/first.js" };
module.exports = () => {
  const alias = config;
  alias.globalTeardown = "<rootDir>/second.js";
  return config;
};
