const args = [];
args[1] = { basePath: "/docs" };
const pick = ([...configs]) => configs[0];
export default pick(args);
