export default () => {
  const cfg = {};
  if (process.env.MODE) {
    let cfg = { basePath: "/docs" };
  }
  return cfg;
};
