declare const require: (id: string) => { viaAmbientRequire: () => number };

const lib = require('./lib.js');

console.log(lib.viaAmbientRequire());
