import OpenAI from "openai";
import Anthropic from "@anthropic-ai/sdk";

class Parent {
  static ready = true;
  static chat = { completions: { create() {} } };
}
class Child extends Parent {}
Child.chat.completions.create({});

class Plain {}
Plain.chat.completions.create({});

class Getter {
  static get chat() {
    return { completions: { create() {} } };
  }
}
Getter.chat.completions.create({});

const key = "chat";
class Computed {
  static chat = { completions: { create() {} } };
  static [key] = { completions: { create() {} } };
}
Computed.chat.completions.create({});

class Quoted {
  static "chat" = { completions: { create() {} } };
}
Quoted.chat.completions.create({});

class Setter {
  static set chat(value) {}
  static chat = { completions: { create() {} } };
}
Setter.chat.completions.create({});

class Bare {
  static chat;
}
Bare.chat.completions.create({});

class Foreign extends Anthropic {}
new Foreign().chat.completions.create({});
Foreign.chat.completions.create({});

const Alias = class {
  static chat = new OpenAI().chat;
};
const Renamed = Alias;
Renamed.chat.completions.create({});

class Dynamic {
  static chat = { completions: { create() {} } };
}
function name() {
  return "chat";
}
Dynamic[name()].completions.create({});

function localFn() {}
localFn.chat.completions.create({});

class Loop extends Loop {}
Loop.chat.completions.create({});

class Box extends (function box() {}) {}
Box.chat.completions.create({});

class Block {
  static {}
  static chat = { completions: { create() {} } };
}
Block.chat.completions.create({});

class Hidden {
  static #chat = {};
}
Hidden.chat.completions.create({});

class Indexed {
  static 1 = true;
}
Indexed.chat.completions.create({});

class Missing extends NotAClient {}
Missing.chat.completions.create({});

class Before {
  static client = {};
}
class After {
  static client = new OpenAI();
}
let Supers = Before;
Supers = After;
class Next extends Supers {}
Next.client.chat.completions.create({});

class Holder {
  static client = {};
}
Holder.client = new OpenAI();
Holder.client.chat.completions.create({});

class Owner {
  static client = {};
}
class Reader extends Owner {}
Owner.client = new OpenAI();
Reader.client.chat.completions.create({});

class Source {
  static client = {};
}
const Through = Source;
Source.client = new OpenAI();
Through.client.chat.completions.create({});

const Anonymous = class {
  static client = {};
};
Anonymous.client = new OpenAI();
Anonymous.client.chat.completions.create({});

let Absent;
class UsesAbsent extends Absent {}
UsesAbsent.client.chat.completions.create({});

const left = right;
const right = left;
class Cycle extends left {}
Cycle.client.chat.completions.create({});

const { Taken } = { Taken: class { static client = {} } };
class FromPattern extends Taken {}
FromPattern.client.chat.completions.create({});

class Local {
  static chat = { completions: { create() {} } };
  static #cache;
}
Local.chat.completions.create({});

class FieldThenMethod {
  static client = new OpenAI();
  static client() {}
}
FieldThenMethod.client.chat.completions.create({});

class StaticBlockWrite {
  static client = {};
  static {
    this.client = new OpenAI();
  }
}
StaticBlockWrite.client.chat.completions.create({});

class InstanceField {
  chat = new OpenAI();
}
InstanceField.chat.completions.create({});

class InitializerThisWrite {
  static client = {};
  static safe = { chat: { completions: { create() {} } } };
  static initialized = (this.client = new OpenAI());
}
InitializerThisWrite.client.chat.completions.create({});
InitializerThisWrite.safe.chat.completions.create({});

class ArrowInitializerWrite {
  static client = {};
  static init = (() => {
    this.client = new OpenAI();
  })();
}
ArrowInitializerWrite.client.chat.completions.create({});

class MethodFnInitializer {
  static client = { chat: { completions: { create() {} } } };
  static fn = function () {
    this.client = new OpenAI();
  };
}
MethodFnInitializer.client.chat.completions.create({});

class OuterSdk {
  static Inner = class {
    static client = new OpenAI();
  };
}
OuterSdk.Inner.client.chat.completions.create({});

class OuterLocal {
  static Inner = class {
    static local = { chat: { completions: { create() {} } } };
  };
}
OuterLocal.Inner.local.chat.completions.create({});

class StaticCycle {
  static loop = StaticCycle;
}
StaticCycle.loop.loop.client.chat.completions.create({});
