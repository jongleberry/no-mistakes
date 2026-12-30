const config = { testTimeout: 5000 };
function update(value) { value.testTimeout = 10000; }
module.exports = () => {
  update(config);
  return config;
};
