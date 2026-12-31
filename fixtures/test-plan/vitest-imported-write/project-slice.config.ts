import { useSlice } from "./elements";
const items = [{ test: { include: ["base.test.ts"] } }];
useSlice(items);
export default { test: { projects: items } };
