const pick = (mode, ...configs) => configs[0];
const args = [{}, { basePath: "/docs" }];
export default pick(...["live", ...args]);
