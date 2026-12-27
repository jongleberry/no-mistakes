const pick = (...[...[config]]) => config;
export default pick({}, { basePath: "/docs" });
