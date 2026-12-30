const config = { setupFilesAfterEnv: ["<rootDir>/first.js"] };
module.exports = () => {
  config.setupFilesAfterEnv.push("<rootDir>/second.js");
  return config;
};
