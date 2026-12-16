var dir = "browser";
for (var dir of ["e2e"]) {}
export function make() { return [{ name: "web", testDir: dir }]; }
