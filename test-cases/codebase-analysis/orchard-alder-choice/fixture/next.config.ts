const configs = { production: {}, preview: {} };
configs.production.basePath = "/docs";
const pick = options => options.production;
export default process.env.LIVE ? pick(configs) : {};
