const configs = { production: {}, preview: {} };
configs.preview.basePath = "/docs";
const pick = ({ production }) => production;
export default pick(configs);
