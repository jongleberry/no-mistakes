type Maker = unknown;
declare global { var Maker: string }
if (true) {
  var Maker = () => [{ name: "actual", testDir: "browser" }];
}
export { Maker as make };
export * from "./defaults";
