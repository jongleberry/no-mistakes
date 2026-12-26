const pick = (options) => options.deploy;
export default pick({ deploy: { preview: { basePath: "/docs" }, next: {} } }).next;
