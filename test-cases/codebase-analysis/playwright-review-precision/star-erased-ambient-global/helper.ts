interface Maker {}
declare global { var Maker: string }
export { Maker as make };
export * from "./defaults";
