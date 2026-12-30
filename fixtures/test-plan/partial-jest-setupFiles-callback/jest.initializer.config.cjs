module.exports = () => {
  const patterns = ["<rootDir>/known/**/*.test.js"];
  const n = patterns.push("<rootDir>/added/**/*.test.js");
  return { testMatch: patterns };
};
