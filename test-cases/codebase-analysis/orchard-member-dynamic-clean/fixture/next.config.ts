const configs = { production: {}, get preview() { return {}; } };
export default configs[process.env.MODE];
