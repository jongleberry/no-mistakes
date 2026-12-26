export default () => {
  if (process.env.MODE) {
    const configs = { production: { basePath: "/docs" } };
    return configs.production;
  }
  return {};
};
