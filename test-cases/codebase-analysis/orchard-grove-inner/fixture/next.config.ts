export default () => {
  if (process.env.MODE) {
    const configs = { production: { basePath: "/docs" } };
    if (process.env.LIVE) { const active = configs.production; return active; }
  }
  return {};
};
