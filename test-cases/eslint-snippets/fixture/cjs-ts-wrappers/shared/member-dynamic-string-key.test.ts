declare const specifier: string;
const check = require(specifier)["test"];
check("static key", () => {});

declare const test: string;
const unknown = require(specifier)[test];
unknown("runtime key", () => {});
