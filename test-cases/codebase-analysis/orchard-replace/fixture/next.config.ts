export default () => {
  let configs = { production: {}, preview: {} };
  configs = { production: { basePath: "/docs" }, preview: {} };
  return configs.production;
};
