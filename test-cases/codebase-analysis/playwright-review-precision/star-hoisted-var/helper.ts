type Maker = unknown;
if (true) {
  var Maker = () => [{ name: "actual", testDir: "browser" }];
}
export { Maker as make };
export * from "./defaults";
