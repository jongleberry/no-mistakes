const config = { rootDir: "known", roots: ["<rootDir>/known"] };
module.exports = () => {
  config.rootDir = ".";
  return config;
};
