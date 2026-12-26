export default () => {
  const configs = { production: {}, preview: {} };
  configs.production.basePath = "/docs";
  return configs.production;
};
