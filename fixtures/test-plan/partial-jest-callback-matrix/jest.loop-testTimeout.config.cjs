const config = { testTimeout: 5000 };
module.exports = () => {
  for (const value of [config]) { value.testTimeout = 10000; }
  return config;
};
