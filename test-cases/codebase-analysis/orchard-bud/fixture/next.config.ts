export default () => {
  const configs = { production: {}, preview: {} };
  if (process.env.MODE) {
    const chosen = configs.production;
    chosen.basePath = "/docs";
    return configs.production;
  }
  return {};
};
