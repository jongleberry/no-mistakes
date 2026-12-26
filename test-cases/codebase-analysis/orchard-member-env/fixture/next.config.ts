const configs = { production: { basePath: process.env.MOUNT }, preview: { basePath: "/preview" } };
export default configs.production;
