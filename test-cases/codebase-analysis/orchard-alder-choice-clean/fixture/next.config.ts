const configs = { production: {}, preview: {} };
configs.preview.basePath = "/docs";
const pick = options => options.production;
export default process.env.LIVE ? pick(configs) : {};
