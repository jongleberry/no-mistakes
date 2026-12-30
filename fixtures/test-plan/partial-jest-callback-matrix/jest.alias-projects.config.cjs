const config = { projects: ["<rootDir>/known"] };
module.exports = () => {
  const alias = config;
  alias.projects.push("<rootDir>/added");
  return config;
};
