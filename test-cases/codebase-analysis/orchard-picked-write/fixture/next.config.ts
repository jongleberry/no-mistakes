const configs = { production: {}, preview: {} };
configs.production.basePath = "/docs";
const { production: chosen } = configs;
export default chosen;
