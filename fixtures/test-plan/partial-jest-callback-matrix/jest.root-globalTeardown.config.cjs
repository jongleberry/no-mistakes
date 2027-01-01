const config = { rootDir: "known", globalTeardown: "<rootDir>/first.js" };
module.exports = () => {
  config.rootDir = ".";
  return config;
};
