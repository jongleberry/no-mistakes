const config = { rootDir: "known" };
module.exports = () => {
  config.rootDir = ".";
  return config;
};
