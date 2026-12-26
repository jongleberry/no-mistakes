const configs = { production: {}, preview: {} };
Reflect.set(configs, "preview", { basePath: "/docs" });
export default configs.production;
