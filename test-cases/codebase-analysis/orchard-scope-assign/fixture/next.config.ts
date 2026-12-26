export default () => {
  const configs = { production: {}, preview: {} };
  const chosen = configs.production;
  Object.assign(chosen, { basePath: "/docs" });
  return chosen;
};
