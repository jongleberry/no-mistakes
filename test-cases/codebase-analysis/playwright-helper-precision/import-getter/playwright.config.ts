import { obj } from "./helper";
function make() { const v = obj.x; return [{ name: "web", testDir: "browser" }]; }
export default { projects: make() };
