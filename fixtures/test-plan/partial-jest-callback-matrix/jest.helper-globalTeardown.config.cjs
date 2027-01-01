const config = { globalTeardown: "<rootDir>/first.js" };
function update() { config.globalTeardown = "<rootDir>/second.js"; }
module.exports = () => {
  update();
  return config;
};
