const configs = { production: {}, preview: {} };
configs.production.basePath = "/docs";
const { preview: chosen } = configs;
export default chosen;
