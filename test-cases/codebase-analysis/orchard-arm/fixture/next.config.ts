const configs = { production: { basePath: "/docs" }, preview: {} };
export default process.env.MODE ? configs.production : {};
