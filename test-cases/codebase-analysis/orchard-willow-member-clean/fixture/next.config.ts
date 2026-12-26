export default () => {
  function pick(options) { return options; }
  return pick({ next: { basePath: "/docs" }, other: {} }).other;
};
