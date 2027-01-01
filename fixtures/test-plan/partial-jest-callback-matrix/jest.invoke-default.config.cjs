const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
const { testMatch = [] } = config;
module.exports = () => {
  testMatch.push("<rootDir>/added/**/*.test.js");
  return config;
};
