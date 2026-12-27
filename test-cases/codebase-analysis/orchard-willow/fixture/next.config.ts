export default () => {
  function pick(options) { return options.next; }
  return pick({ next: { basePath: "/docs" }, other: {} });
};
