const config = { setupFilesAfterEnv: ["<rootDir>/first.js"] };
module.exports = () => {
  const alias = config;
  alias.setupFilesAfterEnv.push("<rootDir>/second.js");
  return config;
};
