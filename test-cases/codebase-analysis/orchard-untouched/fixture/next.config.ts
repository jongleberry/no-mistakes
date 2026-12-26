export default () => {
  let cfg = {};
  cfg = { compress: true };
  const alias = cfg;
  Object.assign(alias, { images: {} });
  return cfg;
};
