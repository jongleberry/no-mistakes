import { objectField } from "./elements";
const include = ["base.test.ts"];
const options = { files: include };
const result = objectField(options);
result.push("added.test.ts");
export default { test: { include } };
