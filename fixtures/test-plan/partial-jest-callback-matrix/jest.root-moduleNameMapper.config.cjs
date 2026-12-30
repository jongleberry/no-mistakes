const config = { rootDir: "known", moduleNameMapper: { "^first$": "<rootDir>/first.js" } };
module.exports = () => {
  config.rootDir = ".";
  return config;
};
