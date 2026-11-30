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
