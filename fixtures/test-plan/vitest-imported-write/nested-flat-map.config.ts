import { useFlatMap } from "./elements";
const include = ["base.test.ts"];
const items = [include];
useFlatMap(items);
export default { test: { include } };
