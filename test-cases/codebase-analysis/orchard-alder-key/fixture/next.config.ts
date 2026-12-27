const configs = { production: {}, preview: {} };
configs.production.basePath = "/docs";
const pick = ({ production }) => production;
export default pick(configs);
