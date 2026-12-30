const config = { roots: ["<rootDir>/known"] };
module.exports = () => {
  const alias = config;
  alias.roots.push("<rootDir>/added");
  return config;
};
