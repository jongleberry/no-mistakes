const patterns = ["<rootDir>/known/**/*.test.js"];
module.exports = () => {
  const alias = patterns;
  alias.unshift("<rootDir>/added/**/*.test.js");
  return { testMatch: patterns };
};
