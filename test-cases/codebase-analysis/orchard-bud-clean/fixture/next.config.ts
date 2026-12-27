export default () => {
  const configs = { production: {}, preview: {} };
  if (process.env.MODE) {
    const chosen = configs.preview;
    chosen.basePath = "/docs";
    return configs.production;
  }
  return {};
};
