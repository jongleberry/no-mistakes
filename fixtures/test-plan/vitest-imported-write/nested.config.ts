import { extend } from "./helper";
const project = { test: { name: "a", include: ["base.test.ts"] } };
extend(project.test.include);
export default { test: { projects: [project] } };
