declare const mod: string;
declare const fallback: any;

const dynamicReact = require(mod);
let reassignedReact = require("react");
reassignedReact = fallback;

export function DynamicUse() {
  return dynamicReact.use(Promise.resolve(1));
}

export function ReassignedUse() {
  return reassignedReact.use(Promise.resolve(1));
}
