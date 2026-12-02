const check = require("vitest")["test"];
const items: number[] = [];
check("static key", () => {
  items.push(1);
});

declare const test: string;
const unknown = require("vitest")[test];
unknown("runtime key", () => {
  items.push(2);
});
