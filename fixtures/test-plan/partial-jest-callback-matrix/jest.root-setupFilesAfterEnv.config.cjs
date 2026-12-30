const config = { rootDir: "known", setupFilesAfterEnv: ["<rootDir>/first.js"] };
module.exports = () => {
  config.rootDir = ".";
  return config;
};
