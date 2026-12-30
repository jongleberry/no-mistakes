const config = { rootDir: "known", testTimeout: 5000 };
module.exports = () => {
  config.rootDir = ".";
  return config;
};
