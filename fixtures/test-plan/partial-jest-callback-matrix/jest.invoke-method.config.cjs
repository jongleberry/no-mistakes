const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
const helper = { add() { config.testMatch.push("<rootDir>/added/**/*.test.js"); } };
module.exports = () => {
  helper.add();
  return config;
};
