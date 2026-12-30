const config = { projects: ["<rootDir>/known"] };
function update(value) { value.projects.push("<rootDir>/added"); }
module.exports = () => {
  update(config);
  return config;
};
