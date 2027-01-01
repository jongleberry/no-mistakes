const config = { displayName: "first" };
function update() { config.displayName = "second"; }
module.exports = () => {
  update();
  return config;
};
