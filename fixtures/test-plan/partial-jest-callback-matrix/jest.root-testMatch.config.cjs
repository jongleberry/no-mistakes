const config = { rootDir: "known", testMatch: ["<rootDir>/known/**/*.test.js"] };
module.exports = () => {
  config.rootDir = ".";
  return config;
};
