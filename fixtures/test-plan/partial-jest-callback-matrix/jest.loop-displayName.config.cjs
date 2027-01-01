const config = { displayName: "first" };
module.exports = () => {
  for (const value of [config]) { value.displayName = "second"; }
  return config;
};
