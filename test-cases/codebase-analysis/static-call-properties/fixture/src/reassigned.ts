let Kept = require("@app/settings").Setting;
let FromArray = require("@app/settings").Setting;
[FromArray] = others;
let FromObject = require("@app/settings").Setting;
({ FromObject } = others);
let FromLoop = require("@app/settings").Setting;
for (FromLoop of list);
let FromKeys = require("@app/settings").Setting;
for (FromKeys in list);
let Counted = require("@app/settings").Setting;
Counted++;
let Added = require("@app/settings").Setting;
Added += 1;
let Fallback = require("@app/settings").Setting;
Fallback ??= other;
var Again = require("@app/settings").Setting;
var Again = other;

// The destructured value of an assignment is traced, but not proven.
let Assigned;
({ Setting: Assigned } = require("@app/settings"));
let Defaulted;
({ Setting: Defaulted = other } = require("@app/settings"));
let Setting;
({ Setting } = require("@app/settings"));
let Rest;
({ ...Rest } = require("@app/settings"));
let Logical;
Logical ||= require("@app/settings").Setting;

export const all = [
  new Kept({ key: "never-reassigned" }),
  new FromArray({ key: "array-destructured" }),
  new FromObject({ key: "object-destructured" }),
  new FromLoop({ key: "for-of" }),
  new FromKeys({ key: "for-in" }),
  new Counted({ key: "update" }),
  new Added({ key: "compound" }),
  new Fallback({ key: "logical-fallback" }),
  new Again({ key: "var-again" }),
  new Assigned({ key: "destructuring-assigned" }),
  new Defaulted({ key: "destructuring-defaulted" }),
  new Setting({ key: "shorthand-assigned" }),
  new Rest.Setting({ key: "rest-assigned" }),
  new Logical({ key: "logical-assigned" }),
];
