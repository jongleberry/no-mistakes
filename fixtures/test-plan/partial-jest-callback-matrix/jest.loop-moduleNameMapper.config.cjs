const config = { moduleNameMapper: { "^first$": "<rootDir>/first.js" } };
module.exports = () => {
  for (const value of [config]) { value.moduleNameMapper = { "^second$": "<rootDir>/second.js" }; }
  return config;
};
