const config = { rootDir: "known", testPathIgnorePatterns: ["/added/"] };
module.exports = () => {
  config.rootDir = ".";
  return config;
};
