export default () => {
  const configs = { production: {}, preview: {} };
  if (process.env.MODE) {
    const { production: chosen } = configs;
    chosen.basePath = "/docs";
  }
  return configs.production;
};
