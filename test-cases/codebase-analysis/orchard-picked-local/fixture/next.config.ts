export default () => {
  const configs = { production: {}, preview: {} };
  configs.production.basePath = "/docs";
  const { production: chosen } = configs;
  return chosen;
};
