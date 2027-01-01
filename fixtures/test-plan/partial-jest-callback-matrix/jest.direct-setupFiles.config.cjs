const config = { setupFiles: ["<rootDir>/first.js"] };
module.exports = () => {
  config.setupFiles.push("<rootDir>/second.js");
  return config;
};
