export default () => {
  const configs = { production: {}, preview: {} };
  configs.production.basePath = "/docs";
  const { preview: chosen } = configs;
  return chosen;
};
