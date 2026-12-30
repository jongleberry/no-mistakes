const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
const { settings: { testMatch } } = { settings: config };
module.exports = () => {
  testMatch.push("<rootDir>/added/**/*.test.js");
  return config;
};
