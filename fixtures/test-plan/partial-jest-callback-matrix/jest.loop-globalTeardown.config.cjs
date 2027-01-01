const config = { globalTeardown: "<rootDir>/first.js" };
module.exports = () => {
  for (const value of [config]) { value.globalTeardown = "<rootDir>/second.js"; }
  return config;
};
