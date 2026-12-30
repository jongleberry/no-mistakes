const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
const add = function () { const list = config.testMatch; list.push("<rootDir>/added/**/*.test.js"); };
module.exports = () => {
  add();
  return config;
};
