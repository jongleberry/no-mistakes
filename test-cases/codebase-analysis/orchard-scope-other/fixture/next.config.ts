export default () => {
  const configs = { production: {}, preview: {} };
  configs.production.compress = true;
  return configs.production;
};
