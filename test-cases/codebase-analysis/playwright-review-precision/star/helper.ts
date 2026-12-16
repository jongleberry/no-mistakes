function localMake(dir = "e2e") { return [{ name: "real", testDir: dir }]; }
export { localMake as make };
export * from "./defaults";
