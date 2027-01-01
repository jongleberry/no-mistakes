const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
module.exports = () => {
  (() => { const list = config.testMatch; list.push("<rootDir>/added/**/*.test.js"); })();
  return config;
};
