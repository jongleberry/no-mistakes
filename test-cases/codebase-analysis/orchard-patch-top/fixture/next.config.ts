const configs = { production: {}, preview: {} };
Reflect.set(configs, "production", { basePath: "/docs" });
export default configs.production;
