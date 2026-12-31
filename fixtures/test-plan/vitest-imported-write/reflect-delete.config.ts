import { reflectDelete } from "./uses";
const include = ["base.test.ts"];
reflectDelete(include);
export default { test: { include } };
