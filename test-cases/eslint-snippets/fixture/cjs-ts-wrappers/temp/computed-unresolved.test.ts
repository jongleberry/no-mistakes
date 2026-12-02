const spec = "node:fs";
const method = "writeFileSync";
const loaded = require(spec);
loaded[method]("/tmp/result", "");
const { [method]: write } = require(spec);
write("/tmp/result", "");

const { promises: { writeFile }, ...rest } = require(spec);
writeFile("/tmp/demo", "");
rest.realpath.native("/tmp/demo");
