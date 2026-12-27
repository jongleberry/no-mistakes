export default () => {
  let cfg;
  cfg = {};
  const merged = Object.assign(cfg, { basePath: '/docs' });
  return cfg;
};
