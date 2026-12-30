const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
const add = function () { config.testMatch.push("<rootDir>/added/**/*.test.js"); };
module.exports = () => {
  add();
  return config;
};
