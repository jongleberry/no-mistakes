const config = { rootDir: "known", displayName: "first" };
module.exports = () => {
  config.rootDir = ".";
  return config;
};
