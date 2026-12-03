import OpenAI from "openai";

class Replaced {
  constructor() {
    return new OpenAI();
  }
}
new Replaced().chat.completions.create({});

class Plain {
  constructor() {
    this.ready = true;
  }
}
new Plain().chat.completions.create({});

class Derived extends OpenAI {
  constructor() {
    super();
  }
}
new Derived().chat.completions.create({});

class StillSdk extends OpenAI {
  constructor() {
    super();
    return 0;
  }
}
new StillSdk().chat.completions.create({});

class Sometimes extends OpenAI {
  constructor(flag) {
    super();
    if (flag) return {};
  }
}
new Sometimes(true).chat.completions.create({});

class Opaque {
  constructor(value) {
    return value;
  }
}
new Opaque(new OpenAI()).chat.completions.create({});

class Local {
  constructor() {
    return { chat: { completions: { create() {} } } };
  }
}
new Local().chat.completions.create({});

class Tagged extends OpenAI {
  constructor(flag) {
    super();
    if (flag === 1) return `kept`;
    if (flag === 2) return 1 + 0;
    if (flag === 3) return void 0;
    if (flag === 4) return ++flag;
    return undefined;
  }
}
new Tagged(1).chat.completions.create({});

class Bare extends OpenAI {
  constructor() {
    super();
    return;
  }
}
new Bare().chat.completions.create({});

class Shadowed extends OpenAI {
  constructor() {
    super();
    const undefined = {};
    return undefined;
  }
}
new Shadowed().chat.completions.create({});

class Pattern extends OpenAI {
  constructor() {
    super();
    return /kept/;
  }
}
new Pattern().chat.completions.create({});

class Factory {
  constructor() {
    return new OpenAI();
  }
  static chat = { completions: { create() {} } };
}
Factory.chat.completions.create({});
new Factory().chat.completions.create({});

class StaticSdk {
  static chat = new OpenAI().chat;
}
StaticSdk.chat.completions.create({});

const Value = class {
  constructor() {
    return new OpenAI();
  }
  static chat = { completions: { create() {} } };
};
Value.chat.completions.create({});
new Value().chat.completions.create({});
