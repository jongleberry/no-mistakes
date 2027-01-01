const config = { rootDir: "known" };
module.exports = () => {
  for (const value of [config]) { value.rootDir = "."; }
  return config;
};
