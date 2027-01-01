const config = { moduleNameMapper: { "^first$": "<rootDir>/first.js" } };
module.exports = () => {
  config.moduleNameMapper = { "^second$": "<rootDir>/second.js" };
  return config;
};
