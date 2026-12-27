import { readdirSync } from "node:fs";
export function read() { return []; }
export function quiet() { return readdirSync(process.cwd()); }
export class Scanner { static read() { return readdirSync(process.cwd()); } }
class Base { static list() { return readdirSync(process.cwd()); } }
export class Child extends Base {}
// The source and runtime function must have distinct callable IDs.
export function scan(root, paths) { return readdirSync(paths.dir ?? root); }
export function run(cb: () => unknown) { return cb(); }
export function ignore(cb: () => unknown) { return cb(); }
function invoke(cb: () => unknown) { return cb(); }
export function forward(cb: () => unknown) { return invoke(cb); }
export class Runner { constructor(cb) { cb(); } }
export * as tools from "./tools";
export function dispatch(cb) { return cb(); }
export function nested(cb) { return cb(); }
export function stale(cb) { return cb(); }
export function live(cb) { return cb(); }
export function start() {}
export function across(cb) { return cb(); }
export function launch() {}
export function share(cb) { return cb(); }
export function pipe(cb) { return cb(); }
export function begin() {}
function noop() {}
export function chain(cb) { cb(noop); }
export function preset(cb = noop) { cb(); }
export function keep(cb) { cb(); }
export function enter() {}
export function enumerate(cb) { cb(process.cwd()); }
