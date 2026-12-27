export default () => {
  const configs = { production: {}, preview: {} };
  if (process.env.MODE) {
    const { preview: chosen } = configs;
    chosen.basePath = "/docs";
  }
  return configs.production;
};
