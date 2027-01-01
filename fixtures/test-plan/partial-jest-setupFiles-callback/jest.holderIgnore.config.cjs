const config = { testPathIgnorePatterns: ["/added/"] };
module.exports = () => {
  config.testPathIgnorePatterns.length = 0;
  return { ...config };
};
