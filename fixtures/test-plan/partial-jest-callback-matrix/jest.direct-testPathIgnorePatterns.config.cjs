const config = { testPathIgnorePatterns: ["/added/"] };
module.exports = () => {
  config.testPathIgnorePatterns.pop();
  return config;
};
