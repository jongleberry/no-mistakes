import { install } from "./writer.mjs";
export const Trigger = async () => {};
export const first = { cb: Promise.resolve(Trigger) ?? (() => {}) };
