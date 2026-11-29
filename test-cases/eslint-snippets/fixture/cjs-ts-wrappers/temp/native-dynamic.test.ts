declare const moduleName: string;
const fs = require(moduleName);
fs.realpath.native("/tmp/demo");
fs.realpathSync.native("/tmp/demo");
(fs.realpath as any).native("/tmp/demo");
