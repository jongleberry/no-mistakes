const config = { globalTeardown: "<rootDir>/first.js" };
function update(value) { value.globalTeardown = "<rootDir>/second.js"; }
module.exports = () => {
  update(config);
  return config;
};
