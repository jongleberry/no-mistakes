const config = { setupFilesAfterEnv: ["<rootDir>/first.js"] };
module.exports = () => {
  for (const value of [config]) { value.setupFilesAfterEnv.push("<rootDir>/second.js"); }
  return config;
};
