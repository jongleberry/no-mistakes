type Maker = unknown;
export default function Maker() {
  return [{ name: "actual", testDir: "browser" }];
}
export { Maker as make };
export * from "./defaults";
