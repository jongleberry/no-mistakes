import OpenAI from "openai";
const flag = true;
const a0 = new OpenAI();
const a1 = flag ? a0 : a0;
const a2 = flag ? a1 : a1;
const a3 = flag ? a2 : a2;
a3.chat.completions.create({});
const b0 = new OpenAI();
const b1 = flag ? b0 : b0;
const b2 = flag ? b1 : b1;
const b3 = flag ? b2 : b2;
const b4 = flag ? b3 : b3;
const b5 = flag ? b4 : b4;
const b6 = flag ? b5 : b5;
b6.chat.completions.create({});
b4.chat.completions.create({});
b3.chat.completions.create({});
const c0 = new OpenAI();
const c1 = flag ? c0 : c0;
const c2 = flag ? c1 : c1;
const c3 = flag ? c2 : c2;
const c4 = flag ? c3 : c3;
c2.chat.completions.create({});
c4.chat.completions.create({});
function leaf(k) { if (k === 1) return new OpenAI(); return new OpenAI(); }
function outer(k) { if (k === 1) return leaf(1); return leaf(2); }
outer(0).chat.completions.create({});
function mixed(x) { if (x) return x; return new OpenAI(); }
mixed(flag).chat.completions.create({});
const arrowClient = () => new OpenAI();
arrowClient().chat.completions.create({});
const p0 = { client: {} };
let p1 = p0; p1 = p0;
let p2 = p1; p2 = p1;
let p3 = p2; p3 = p2;
let p4 = p3; p4 = p3;
let p5 = p4; p5 = p4;
let p6 = p5; p6 = p5;
let p7 = p6; p7 = p6;
void p7;
const { client: { chat: { completions: budgeted } } } = p0;
budgeted.create({});
const { completions: exact } = a0.chat.completions;
void exact;
for (const [{ completions: sdkIter }] of flag ? [[new OpenAI()]] : [[new OpenAI()]]) {
  void sdkIter;
}
export function unrelated(req, entries) {
  const { id, 0: first } = req;
  const [head, ...tail] = entries;
  for (const [k, v] of entries) { void k; void v; }
  for (const item of entries) { void item; }
  return req.items.map((x) => x.name).join(id ?? first ?? head ?? tail);
}
