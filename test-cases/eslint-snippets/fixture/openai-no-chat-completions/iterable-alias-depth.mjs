import makeRows from "openai";

const rows = [new makeRows()];
const alias1 = rows;
const alias2 = alias1;
const alias3 = alias2;
const alias4 = alias3;
const alias5 = alias4;
const alias6 = alias5;
const alias7 = alias6;
const alias8 = alias7;
const alias9 = alias8;
for (const { chat: { completions } } of alias9) {}
for (const [[{ chat: { completions } }]] of [makeRows()]) {}

const factoryRow = makeRows();
for (const [[{ chat: { completions } }]] of [factoryRow]) {}
