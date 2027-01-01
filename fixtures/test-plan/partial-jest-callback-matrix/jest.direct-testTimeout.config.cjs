const config = { testTimeout: 5000 };
module.exports = () => {
  config.testTimeout = 10000;
  return config;
};
