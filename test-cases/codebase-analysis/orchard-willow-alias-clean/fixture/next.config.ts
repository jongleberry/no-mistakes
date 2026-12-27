export default () => {
  function pick(options) { return options.other; }
  const build = pick;
  return build({ next: { basePath: "/docs" }, other: {} });
};
