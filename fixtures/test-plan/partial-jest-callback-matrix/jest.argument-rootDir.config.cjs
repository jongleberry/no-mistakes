const config = { rootDir: "known" };
function update(value) { value.rootDir = "."; }
module.exports = () => {
  update(config);
  return config;
};
