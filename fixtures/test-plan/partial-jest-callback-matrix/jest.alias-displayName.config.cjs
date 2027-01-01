const config = { displayName: "first" };
module.exports = () => {
  const alias = config;
  alias.displayName = "second";
  return config;
};
