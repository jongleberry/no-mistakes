const plugins = ["./outer"];
module.exports = () => {
  if (flag) {
    const plugins = ["./inner"];
    return { plugins };
  }
  return {};
};
