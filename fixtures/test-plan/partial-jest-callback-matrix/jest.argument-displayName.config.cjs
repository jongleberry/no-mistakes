const config = { displayName: "first" };
function update(value) { value.displayName = "second"; }
module.exports = () => {
  update(config);
  return config;
};
