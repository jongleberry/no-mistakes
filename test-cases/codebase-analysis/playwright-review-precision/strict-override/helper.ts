var dir = "browser";
dir = "e2e";
export function make() { return [{ name: "web", ...{ testDir: dir }, testDir: "browser" }]; }
