import { extend } from "./helper";
const shared = ["base.test.ts"];
extend(shared);
export default { test: { include: [...shared] } };
