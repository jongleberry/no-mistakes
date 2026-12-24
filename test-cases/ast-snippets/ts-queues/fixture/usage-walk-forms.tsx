import { q } from "./queues";

export function loops(items: string[]) {
  for (let i = 0; i < 1; i++) q.add("for");
  for (const item of items) q.add("for-of");
  for (const key in items) q.add("for-in");
  while (items.length) q.add("while");
  do q.add("do");
  while (items.length);
}

switch (kind) {
  case "a":
    q.add("switch-case");
    break;
  default:
    q.add("switch-default");
}

try {
  q.add("try");
} catch {
  q.add("catch");
} finally {
  q.add("finally");
}

export class Producer {
  method() {
    q.add("class-method");
  }
  field = () => q.add("class-field");
  static {
    q.add("static-block");
  }
}

export default function () {
  q.add("export-default");
}

export const expression = function () {
  q.add("function-expression");
};

new Promise((done) => done(q.add("new-promise")));
const array = [q.add("array")];
const object = { member: q.add("object-member") };
run({ onDone: () => q.add("option-member") });
ready ? q.add("conditional-then") : q.add("conditional-else");
ready && q.add("logical");
let assigned;
assigned = q.add("assignment");
const text = `${q.add("template")}`;
void q.add("void");
q?.add("optional-call");
export const view = <button onClick={() => q.add("jsx-handler")} />;

async function wrapped() {
  await (q.add("wrapped") as Promise<unknown>)!;
}

export const worker = new Worker("emails", async () => {
  for (const item of items) q.add("worker-handler");
});

function start() {
  if (ready) return new Worker("nested");
}

export const browser = new Worker(new URL("./w.js", import.meta.url));
