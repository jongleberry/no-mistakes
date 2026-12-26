const config = { basePath: "/docs", compress: true };
config.basePath = process.env.PEAR_MOUNT ?? "/docs";
export default config;
