const config = { rootDir: "known", projects: ["<rootDir>/known"] };
module.exports = () => {
  config.rootDir = ".";
  return config;
};
