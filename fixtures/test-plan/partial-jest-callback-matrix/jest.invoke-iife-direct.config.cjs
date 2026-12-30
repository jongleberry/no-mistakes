const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
module.exports = () => {
  (() => { config.testMatch.push("<rootDir>/added/**/*.test.js"); })();
  return config;
};
