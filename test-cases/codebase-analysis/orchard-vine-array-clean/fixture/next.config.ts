const pick = ([mode, ...configs]) => configs[0];
export default pick(["live", {}, { basePath: "/docs" }]);
