import { install } from "./writer.mjs";
const Trigger = async () => {};
export const first = { cb: Promise.resolve(Trigger) ?? (() => {}) };
