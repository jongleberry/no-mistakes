import { useIterate } from "./elements";
const include = ["base.test.ts"];
const items = [include];
useIterate(items);
export default { test: { include } };
