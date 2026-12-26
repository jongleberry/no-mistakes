const configs = { production: {}, preview: {} };
const chosen = configs.production;
chosen.basePath = "/docs";
export default () => configs.production;
