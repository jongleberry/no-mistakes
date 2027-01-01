const config = { globalSetup: "<rootDir>/first.js" };
function update() { config.globalSetup = "<rootDir>/second.js"; }
module.exports = () => {
  update();
  return config;
};
