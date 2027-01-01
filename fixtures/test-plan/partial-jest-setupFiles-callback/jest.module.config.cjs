const testMatch = ["<rootDir>/known/**/*.test.js"];
module.exports = () => {
  testMatch.push("<rootDir>/added/**/*.test.js");
  return { testMatch };
};
