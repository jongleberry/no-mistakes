const config = { globalSetup: "<rootDir>/first.js" };
function update(value) { value.globalSetup = "<rootDir>/second.js"; }
module.exports = () => {
  update(config);
  return config;
};
