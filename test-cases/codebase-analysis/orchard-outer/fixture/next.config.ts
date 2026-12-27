const configs = { production: {}, preview: {} };
configs.production.basePath = "/docs";
export default () => configs.production;
