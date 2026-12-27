export function pipe(cb) { return cb(); }
export function begin() {}
export function chain(cb) { return []; }
export function dispatch(cb) { cb(); }
export function quiet() {}
export function start() {}
export function setup() {}
export function forward(fn) {}
