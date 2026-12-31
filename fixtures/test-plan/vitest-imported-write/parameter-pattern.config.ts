import { destructured } from "./elements";
const include = ["base.test.ts"];
const items = [include];
const result = destructured(items);
export default { test: { include } };
