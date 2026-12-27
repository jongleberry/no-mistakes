function pick(mode: string, options = { next: { basePath: "/docs" } }) { return options.next; }
export default pick("live", { next: {} });
