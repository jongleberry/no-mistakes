const config = { moduleNameMapper: { "^first$": "<rootDir>/first.js" } };
module.exports = () => {
  const alias = config;
  alias.moduleNameMapper = { "^second$": "<rootDir>/second.js" };
  return config;
};
