const config = { globalSetup: "<rootDir>/first.js" };
module.exports = () => {
  for (const value of [config]) { value.globalSetup = "<rootDir>/second.js"; }
  return config;
};
