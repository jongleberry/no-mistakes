export default () => {
  const configs = { production: { basePath: "/docs" }, preview: {} };
  return configs.production;
};
