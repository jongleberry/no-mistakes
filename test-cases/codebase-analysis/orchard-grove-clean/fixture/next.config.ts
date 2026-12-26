export default () => {
  const configs = { production: { basePath: "/docs" } };
  if (process.env.MODE) {
    const configs = { production: {} };
    return configs.production;
  }
  return {};
};
