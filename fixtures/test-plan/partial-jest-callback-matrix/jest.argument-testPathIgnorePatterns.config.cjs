const config = { testPathIgnorePatterns: ["/added/"] };
function update(value) { value.testPathIgnorePatterns.pop(); }
module.exports = () => {
  update(config);
  return config;
};
