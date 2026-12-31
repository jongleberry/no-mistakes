import { generate } from "./elements";
const include = ["base.test.ts"];
const result = generate(include);
export default { test: { include } };
