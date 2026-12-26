const wrap = (config: object) => ({ ...config, compress: true });
export default wrap({ basePath: "/docs" });
