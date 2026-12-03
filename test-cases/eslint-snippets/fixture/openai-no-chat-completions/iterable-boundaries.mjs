import OpenAI from "openai";
import batches from "./batches.js";
const obj0 = { chat: { completions: { create() {} } } };
const obj1 = obj0;
const obj2 = obj1;
const obj3 = obj2;
const obj4 = obj3;
const obj5 = obj4;
const obj6 = obj5;
const obj7 = obj6;
const obj8 = obj7;
const obj9 = obj8;
const obj10 = obj9;
const holder = { client: obj10 };
holder.client.chat.completions.create({});
const { client: { chat: { completions: fromHolder } } = new OpenAI() } = { client: obj10 };
void fromHolder;
const cls0 = class extends OpenAI {};
const cls1 = cls0;
const cls2 = cls1;
const cls3 = cls2;
const cls4 = cls3;
const cls5 = cls4;
const cls6 = cls5;
const cls7 = cls6;
const cls8 = cls7;
const cls9 = cls8;
const cls10 = cls9;
new cls10().chat.completions.create({});
const arr0 = [new OpenAI()];
const arr1 = arr0;
const arr2 = arr1;
const arr3 = arr2;
const arr4 = arr3;
const arr5 = arr4;
const arr6 = arr5;
const arr7 = arr6;
const arr8 = arr7;
const arr9 = arr8;
const arr10 = arr9;
const [{ chat: { completions: deepArr } } = new OpenAI()] = arr10;
void deepArr;
function withShadowedUndefined() {
  const undefined = { chat: { completions: { create() {} } } };
  for (const [{ chat: { completions: s } } = new OpenAI()] of [[undefined]]) {
    s.create({});
  }
}
for (const [[{ chat: { completions: ext } }]] of batches) { ext.create({}); }
for (const { chat: { completions: sdkIter } } of OpenAI) { sdkIter.create({}); }
const local = { chat: { completions: { create() {} } } };
const grown = [[local]];
const grownAlias = grown;
const lenAlias = grown.length;
void lenAlias;
grownAlias[1] = [new OpenAI()];
for (const [{ chat: { completions: g } }] of grown) { g.create({}); }

const rowSource = [[new OpenAI()]];
const rowAlias1 = rowSource;
const rowAlias2 = rowAlias1;
const rowAlias3 = rowAlias2;
const rowAlias4 = rowAlias3;
const rowAlias5 = rowAlias4;
const rowAlias6 = rowAlias5;
const rowAlias7 = rowAlias6;
const rowAlias8 = rowAlias7;
for (const [{ chat: { completions } }] of rowAlias7) {}
for (const [{ chat: { completions } }] of rowAlias8) {}
