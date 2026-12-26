const configs = { live: { next: { basePath: "/docs" }, spare: {} } };
export default configs[process.env.MODE].spare;
