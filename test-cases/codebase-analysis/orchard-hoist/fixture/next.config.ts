export default () => {
  if (process.env.MODE) {
    var cfg = { basePath: "/docs" };
  }
  return cfg;
};
