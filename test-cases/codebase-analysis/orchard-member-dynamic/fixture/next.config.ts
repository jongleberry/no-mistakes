const configs = { production: { basePath: "/docs" }, preview: {} };
export default configs[process.env.MODE];
