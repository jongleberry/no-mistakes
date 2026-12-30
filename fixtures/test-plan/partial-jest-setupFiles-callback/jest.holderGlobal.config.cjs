const config = { globalSetup: "<rootDir>/known.js" };
module.exports = () => {
  config.globalSetup = "<rootDir>/added.js";
  return { ...config };
};
