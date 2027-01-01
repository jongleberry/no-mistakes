const config = { rootDir: "known" };
function update() { config.rootDir = "."; }
module.exports = () => {
  update();
  return config;
};
