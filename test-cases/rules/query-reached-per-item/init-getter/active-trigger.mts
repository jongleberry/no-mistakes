import { install } from "./writer.mjs";
class Trigger { static get then() { install(); return undefined; } }
export const first = { cb: Promise.resolve(Trigger) ?? (() => {}) };
