const args = [];
args[0] = { basePath: "/docs" };
const pick = ([mode, ...configs]) => configs[0];
export default pick(args);
