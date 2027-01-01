const config = { projects: ["<rootDir>/known"] };
function update() { config.projects.push("<rootDir>/added"); }
module.exports = () => {
  update();
  return config;
};
