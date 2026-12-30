const config = { testPathIgnorePatterns: ["/added/"] };
module.exports = () => {
  for (const value of [config]) { value.testPathIgnorePatterns.pop(); }
  return config;
};
