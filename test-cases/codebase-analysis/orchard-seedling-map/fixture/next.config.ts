const pick = (options) => options.deploy;
export default pick({ deploy: { next: { basePath: "/docs" } } }).next;
