const config = { testTimeout: 5000 };
module.exports = () => {
  const alias = config;
  alias.testTimeout = 10000;
  return config;
};
