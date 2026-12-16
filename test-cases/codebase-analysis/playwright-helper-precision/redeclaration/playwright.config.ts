var dir = "browser";
var dir;
type dir = string;
function make() { return [{ name: "web", testDir: dir }]; }
export default { projects: make() };
