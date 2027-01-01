const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
const add = () => { const list = config.testMatch; list.push("<rootDir>/added/**/*.test.js"); };
module.exports = () => {
  add();
  return config;
};
