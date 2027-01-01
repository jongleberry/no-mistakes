const config = { projects: ["./known"] };
module.exports = () => {
  config.projects.push("./added");
  return config;
};
