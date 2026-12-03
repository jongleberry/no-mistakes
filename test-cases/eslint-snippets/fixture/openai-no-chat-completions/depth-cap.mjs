import OpenAI from "openai";

const c0 = new OpenAI();
const c1 = c0;
const c2 = c1;
const c3 = c2;
const c4 = c3;
const c5 = c4;
const c6 = c5;
const c7 = c6;
const c8 = c7;
const c9 = c8;
const c10 = c9;
c10.chat.completions.create({});

const w0 = { client: new OpenAI() };
const w1 = { client: w0.client };
const w2 = { client: w1.client };
const w3 = { client: w2.client };
const w4 = { client: w3.client };
const w5 = { client: w4.client };
const w6 = { client: w5.client };
const w7 = { client: w6.client };
const w8 = { client: w7.client };
const w9 = { client: w8.client };
w9.client.chat.completions.create({});

const flag = true;
const d0 = { x: new OpenAI() };
const d1 = flag ? d0.x : d0.x;
const d2 = { x: d1 };
const d3 = flag ? d2.x : d2.x;
const d4 = { x: d3 };
const d5 = flag ? d4.x : d4.x;
const d6 = { x: d5 };
const d7 = flag ? d6.x : d6.x;
const d8 = { x: d7 };
const d9 = flag ? d8.x : d8.x;
const d10 = { x: d9 };
const d11 = flag ? d10.x : d10.x;
const d12 = { x: d11 };
const d13 = flag ? d12.x : d12.x;
const d14 = { x: d13 };
const d15 = flag ? d14.x : d14.x;
const d16 = { x: d15 };
const d17 = flag ? d16.x : d16.x;
const d18 = { x: d17 };
const d19 = flag ? d18.x : d18.x;
const d20 = { x: d19 };
d20.x.chat.completions.create({});

const sdk1 = OpenAI;
const sdk2 = sdk1;
const sdk3 = sdk2;
const sdk4 = sdk3;
const sdk5 = sdk4;
const sdk6 = sdk5;
const sdk7 = sdk6;
const sdk8 = sdk7;
const sdk9 = sdk8;
sdk9.chat.completions.create({});

const array0 = [new OpenAI()];
const array1 = (0, array0);
const array2 = (0, array1);
const array3 = (0, array2);
const array4 = (0, array3);
const array5 = (0, array4);
const array6 = (0, array5);
const array7 = (0, array6);
const array8 = (0, array7);
const array9 = (0, array8);
const [{ chat: { completions: deepArray } }] = array9;
deepArray.create();

new sdk9().chat.completions.create();

const object0 = { client: new OpenAI() };
const object1 = (0, object0);
const object2 = (0, object1);
const object3 = (0, object2);
const object4 = (0, object3);
const object5 = (0, object4);
const object6 = (0, object5);
const object7 = (0, object6);
const object8 = (0, object7);
const object9 = (0, object8);
const wrapper = { nested: object9 };
wrapper.nested.client.chat.completions.create();

const shallowFirst = () => new sdk5();
const throughShallowFirst = () => shallowFirst();
shallowFirst().chat.completions.create();
throughShallowFirst().chat.completions.create();

const deepFirst = () => new sdk5();
const throughDeepFirst = () => deepFirst();
throughDeepFirst().chat.completions.create();
deepFirst().chat.completions.create();

const { default: requiredClient } = require("openai");
const requireLeafFirst = () => requiredClient;
const requireFirstForward1 = () => requireLeafFirst();
const requireFirstForward2 = () => requireFirstForward1();
const requireFirstForward3 = () => requireFirstForward2();
requireLeafFirst().chat.completions.create();
requireFirstForward3().chat.completions.create();

const requireLeafLast = () => requiredClient;
const requireLastForward1 = () => requireLeafLast();
const requireLastForward2 = () => requireLastForward1();
const requireLastForward3 = () => requireLastForward2();
requireLastForward3().chat.completions.create();
requireLeafLast().chat.completions.create();

function makeClient() {
  return new OpenAI();
}
const make1 = makeClient;
const make2 = make1;
const make3 = make2;
const make4 = make3;
const make5 = make4;
const make6 = make5;
const make7 = make6;
make1().chat.completions.create({});
make7().chat.completions.create({});

const holder = { a: { b: { c: { d: {} } } } };
const readWarm = () => holder.a.b.c.d.missing;
const readWarmOuter = () => readWarm();
readWarm().chat.completions.create();
readWarmOuter().chat.completions.create();

const readCold = () => holder.a.b.c.d.missing;
const readColdOuter = () => readCold();
readColdOuter().chat.completions.create();
readCold().chat.completions.create();
