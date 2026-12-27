export default () => {
  if (process.env.MODE) {
    var cfg = { production: { basePath: "/docs" } };
  }
  return cfg.production;
};
