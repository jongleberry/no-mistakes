export default () => {
  const configs = { production: {}, preview: {} };
  Object.assign(configs, { preview: { basePath: "/docs" } });
  return configs.production;
};
