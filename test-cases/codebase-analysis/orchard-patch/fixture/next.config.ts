export default () => {
  const configs = { production: {}, preview: {} };
  Object.assign(configs, { production: { basePath: "/docs" } });
  return configs.production;
};
