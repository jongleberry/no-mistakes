const config = { projects: ["<rootDir>/known"] };
module.exports = () => {
  config.projects.push("<rootDir>/added");
  return config;
};
