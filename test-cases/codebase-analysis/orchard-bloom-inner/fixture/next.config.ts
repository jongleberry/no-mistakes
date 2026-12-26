export default () => {
  if (process.env.MODE) {
    function config() { return { basePath: "/docs" }; }
    return config();
  }
  return {};
};
