import { sweep } from "../../sweep";
import { harmless } from "../../safe";
function send(cb) { return cb(); }
export function pipe(cb) { return send(cb); }
export function begin() { return send(sweep); }
export function other() { send(harmless); }
export function chain(cb) { cb(sweep); }
import { readdirSync } from "node:fs";
function safe() { return []; }
function scan() { return readdirSync(process.cwd()); }
export function dispatch(cb) { cb(); }
export function quiet() { dispatch(safe); }
export function start() { dispatch(scan); }
import { invoke, dispatch as run } from "@thistle/relay";
export function setup() { run(sweep); }
export function forward(fn) { invoke(fn); }
function dormant() { setup(); forward(sweep); }
