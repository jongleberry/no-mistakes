const config = { setupFiles: ["<rootDir>/first.js"] };
module.exports = () => {
  for (const value of [config]) { value.setupFiles.push("<rootDir>/second.js"); }
  return config;
};
