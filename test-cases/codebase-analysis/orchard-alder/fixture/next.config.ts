const configs = { production: {}, preview: {} };
configs.production.basePath = "/docs";
const pick = options => options.production;
export default pick(configs);
