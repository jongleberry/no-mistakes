export default () => {
  const configs = { production: {}, preview: {} };
  const { preview: chosen } = configs;
  chosen.basePath = "/docs";
  return configs.production;
};
