const pick = (...{ 0: ignored, ...configs }) => configs[1];
export default pick({}, { basePath: "/docs" });
