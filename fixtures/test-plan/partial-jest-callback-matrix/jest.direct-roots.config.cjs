const config = { roots: ["<rootDir>/known"] };
module.exports = () => {
  config.roots.push("<rootDir>/added");
  return config;
};
