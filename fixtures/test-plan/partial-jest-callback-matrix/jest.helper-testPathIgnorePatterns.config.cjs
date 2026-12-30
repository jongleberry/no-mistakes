const config = { testPathIgnorePatterns: ["/added/"] };
function update() { config.testPathIgnorePatterns.pop(); }
module.exports = () => {
  update();
  return config;
};
