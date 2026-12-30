const config = { setupFiles: ["<rootDir>/first.js"] };
module.exports = () => {
  const alias = config;
  alias.setupFiles.push("<rootDir>/second.js");
  return config;
};
