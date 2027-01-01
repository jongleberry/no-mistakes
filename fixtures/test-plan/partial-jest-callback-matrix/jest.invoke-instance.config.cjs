const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
class Helper { add() { config.testMatch.push("<rootDir>/added/**/*.test.js"); } }
module.exports = () => {
  new Helper().add();
  return config;
};
