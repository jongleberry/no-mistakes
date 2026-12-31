module.exports = () => {
  const plugins = [];
  if (flag) plugins.push("./extra");
  return { plugins };
};
