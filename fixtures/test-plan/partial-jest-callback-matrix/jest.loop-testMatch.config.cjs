const config = { testMatch: ["<rootDir>/known/**/*.test.js"] };
module.exports = () => {
  for (const value of [config]) { value.testMatch.push("<rootDir>/added/**/*.test.js"); }
  return config;
};
