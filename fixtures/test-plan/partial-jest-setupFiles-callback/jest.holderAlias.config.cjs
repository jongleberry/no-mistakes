const config = { roots: ["<rootDir>/known"] };
const alias = config;
module.exports = () => {
  alias.roots.push("<rootDir>/added");
  return config;
};
