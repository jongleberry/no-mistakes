const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
class Helper { static add() { config.testMatch.push("<rootDir>/added/**/*.test.js"); } }
module.exports = () => {
  Helper.add();
  return config;
};
