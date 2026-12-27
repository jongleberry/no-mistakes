function pick(mode, ...configs) { return configs[1].next; }
export default pick("live", { basePath: "/docs" }, { next: {} });
