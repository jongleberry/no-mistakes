var dir = "browser";
function build(dir = "other") { return [{ name: "web", testDir: dir }]; }
export { build as make };
