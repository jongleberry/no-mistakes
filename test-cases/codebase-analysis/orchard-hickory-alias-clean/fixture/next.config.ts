const helpers = { pick: options => options.preview };
const build = helpers.pick;
export default build({ next: { basePath: "/docs" }, preview: {} });
