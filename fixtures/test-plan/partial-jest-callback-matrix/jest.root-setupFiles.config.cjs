const config = { rootDir: "known", setupFiles: ["<rootDir>/first.js"] };
module.exports = () => {
  config.rootDir = ".";
  return config;
};
