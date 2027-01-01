const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
module.exports = () => {
  const alias = config;
  alias.testMatch.push("<rootDir>/added/**/*.test.js");
  return config;
};
