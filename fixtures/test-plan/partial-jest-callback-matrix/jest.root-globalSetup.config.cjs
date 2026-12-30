const config = { rootDir: "known", globalSetup: "<rootDir>/first.js" };
module.exports = () => {
  config.rootDir = ".";
  return config;
};
