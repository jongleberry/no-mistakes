declare const mod: string;

const reg = require(mod).register;
function onStop() {}

reg(onStop);
