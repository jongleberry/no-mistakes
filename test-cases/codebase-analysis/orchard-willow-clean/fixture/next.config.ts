export default () => {
  function pick(options) { return options.other; }
  return pick({ next: { basePath: "/docs" }, other: {} });
};
