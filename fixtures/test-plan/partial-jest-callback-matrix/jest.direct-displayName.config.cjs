const config = { displayName: "first" };
module.exports = () => {
  config.displayName = "second";
  return config;
};
