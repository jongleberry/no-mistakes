import { useJoin } from "./elements";
const items = [{ test: { include: ["base.test.ts"] } }];
useJoin(items);
export default { test: { projects: items } };
