import OpenAI from "openai";

for (const [[_ignored], [{ chat: { completions } }]] of [[[{}], [new OpenAI()]]]) {
  completions.create({});
}

const local = { chat: { completions: { create() {} } } };
const rows = [
  [[new OpenAI()], [local]],
  [[new OpenAI()], [local]],
];
for (const [[{ chat: { completions } }], [{ chat: { completions: localCompletions } }]] of rows) {
  completions.create({});
  localCompletions.create({});
}

for (const [{ chat: { completions } }, [[{ chat: { completions: nested } }]]] of [
  [new OpenAI(), [[new OpenAI()]]],
]) {
  completions.create({});
  nested.create({});
}

export function send(hidden) {
  for (const [
    [{ chat: { completions } }],
    [{ chat: { completions: localCompletions } }],
    [{ chat: { completions: sdkCompletions } }],
  ] of [[hidden, [local], [new OpenAI()]]]) {
    completions.create({});
    localCompletions.create({});
    sdkCompletions.create({});
  }
}

for (const [[, { chat: { completions } }], [{ chat: { completions: mixed } }]] of [
  [[local, new OpenAI()], [new OpenAI()]],
  [[local, new OpenAI()], [local]],
]) {
  completions.create({});
  mixed.create({});
}

for (const [ignored, ...[[{ chat: { completions } }]]] of [[local, [new OpenAI()]]]) {
  void ignored;
  completions.create({});
}

for (const [{ chat: { completions } } = new OpenAI()] of [[]]) {
  completions.create({});
}

for (const [...{ 0: { chat: { completions: restObj } } }] of [[new OpenAI()]]) {
  void restObj;
}

for (const [[{ chat: { completions: shortRow } }]] of [[]]) {
  void shortRow;
}
