const config = { testTimeout: 5000 };
function update() { config.testTimeout = 10000; }
module.exports = () => {
  update();
  return config;
};
