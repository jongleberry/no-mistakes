import { useIncludes } from "./elements";
const include = ["base.test.ts"];
const items = [include];
useIncludes(items);
export default { test: { include } };
