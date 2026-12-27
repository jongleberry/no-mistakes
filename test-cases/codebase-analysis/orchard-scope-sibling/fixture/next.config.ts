export default () => {
  const configs = { production: {}, preview: {} };
  configs.preview.basePath = "/docs";
  return configs.production;
};
