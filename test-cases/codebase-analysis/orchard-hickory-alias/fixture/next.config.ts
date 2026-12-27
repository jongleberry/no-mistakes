const helpers = { pick: options => options.next };
const build = helpers.pick;
export default build({ next: { basePath: "/docs" }, preview: {} });
