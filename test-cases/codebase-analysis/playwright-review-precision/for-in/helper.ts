var dir = "browser";
for (var dir in { e2e: true }) {}
export function make() { return [{ name: "web", testDir: dir }]; }
