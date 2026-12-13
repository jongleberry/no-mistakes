import * as first from "./dot.js";
import * as second from "./bracket.js";
import label from "./direct.js";
import * as other from "./escape.js";
import * as last from "./live.js";

console.log(first.label, second["label"], label, other, last.label);
import * as receiver from "./receiver.js";
receiver["inspect"]();
import * as mixed from "./mixed.js";
const options: mixed.Options = { title: mixed["label"] };
console.log(options);
