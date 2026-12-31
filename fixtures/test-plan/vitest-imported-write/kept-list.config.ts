import { returnList } from "./uses";
const include = ["base.test.ts"];
const result = returnList(include);
export { result };
export default { test: { include } };
