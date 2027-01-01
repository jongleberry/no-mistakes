const config = { rootDir: "known" };
module.exports = () => {
  const alias = config;
  alias.rootDir = ".";
  return config;
};
