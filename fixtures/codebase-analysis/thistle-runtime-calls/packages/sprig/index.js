import { readdirSync } from "node:fs";
export function read() { return readdirSync(process.cwd()); }
export function quiet() { return []; }
export class Scanner { static read() { return readdirSync(process.cwd()); } }
class Base { static list() { return readdirSync(process.cwd()); } }
export class Child extends Base {}
export function scan(root, paths) { return readdirSync(paths.dir ?? root); }
export function run(cb) { return cb(); }
export function ignore() { return []; }
function invoke(cb) { return cb(); }
export function forward(cb) { return invoke(cb); }
export class Runner { constructor(cb) { cb(); } }
export * as tools from "./tools";
export function dispatch(cb) { return cb(); }
function noop() { return []; }
dispatch(noop);
import { relay } from "@thistle/relay";
export function nested(cb) { return relay(cb); }
export function stale(cb) { return cb(); }
export function live(cb) { return cb(); }
function scanUnused() { return readdirSync(process.cwd()); }
function unused() { stale(scanUnused); }
function scanActive() { return readdirSync(process.cwd()); }
export function start() { live(scanActive); }
export function across(cb) { return cb(); }
import { launch as delegate } from "./launch.js";
export function launch() { delegate(); }
function deliver(cb) { return cb(); }
export function share(cb) { return deliver(cb); }
function never() { deliver(scanUnused); }
import { sweep } from "../../sweep";
function send(cb) { return cb(); }
export function pipe(cb) { return send(cb); }
export function begin() { return send(sweep); }
function inactive() { pipe(sweep); }
export function chain(cb) { cb(sweep); }
import { calm } from "@thistle/relay";
export function preset(cb = calm) { cb(); }
export function keep(cb) { cb(); }
function preserve() { keep(calm); }
export function enter() { preserve(); }
export function enumerate(cb) { cb(process.cwd()); }
