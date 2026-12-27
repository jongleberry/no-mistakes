export default () => {
  const configs = { production: {}, preview: {} };
  const { production: chosen } = configs;
  chosen.basePath = "/docs";
  return configs.production;
};
