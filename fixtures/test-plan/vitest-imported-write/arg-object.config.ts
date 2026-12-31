import { register } from "./helper";
const options = { name: "unit" };
const include = ["base.test.ts"];
const _result = register(options, { files: include });
export default { test: { include } };
