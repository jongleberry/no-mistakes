const config = { testPathIgnorePatterns: ["/added/"] };
module.exports = () => {
  const alias = config;
  alias.testPathIgnorePatterns.pop();
  return config;
};
