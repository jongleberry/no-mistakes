const config = { projects: ["<rootDir>/known"] };
module.exports = () => {
  for (const value of [config]) { value.projects.push("<rootDir>/added"); }
  return config;
};
