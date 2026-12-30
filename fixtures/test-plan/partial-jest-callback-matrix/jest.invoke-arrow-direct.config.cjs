const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
const add = () => { config.testMatch.push("<rootDir>/added/**/*.test.js"); };
module.exports = () => {
  add();
  return config;
};
