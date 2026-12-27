const pick = (...{ 0: ignored, ...configs }) => configs[process.env.INDEX];
export default pick({}, { basePath: "/docs" });
