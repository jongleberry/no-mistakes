import { useFlatMap } from "./elements";
const items = [{ test: { include: ["base.test.ts"] } }];
useFlatMap(items);
export default { test: { projects: items } };
