export default () => {
  function pick(options) { return options.next; }
  const build = pick;
  return build({ next: { basePath: "/docs" }, other: {} });
};
