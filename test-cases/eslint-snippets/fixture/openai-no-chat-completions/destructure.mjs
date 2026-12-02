import OpenAI from "openai";

const client = new OpenAI();
const { completions } = client.chat;
const { create } = client.chat.completions;
const {
  chat: { completions: nested },
} = client;
({ completions: assigned } = client.chat);
function send({ completions: param } = client.chat) {}
const { 1n: skipped, "completions": quoted } = client.chat;

const {
  client: {
    chat: { completions: fromHolder },
  },
} = { client: new OpenAI() };
fromHolder.create({});

const {
  client: {
    chat: { completions: localNested },
  },
} = { client: { chat: { completions: { create() {} } } } };
localNested.create();

function hidden(extra) {
  const {
    client: {
      chat: { completions: hiddenCompletions },
    },
  } = { client: {}, ...extra };
  return hiddenCompletions;
}

const {
  absent: {
    chat: { completions: absentCompletions },
  },
} = { client: new OpenAI() };
void absentCompletions;

const {
  chat: {
    completions: { create: nestedCreate },
  },
} = client;
void nestedCreate;

const {
  0: {
    chat: { completions: indexed },
  },
} = { 0: new OpenAI() };
indexed.create({});

const {
  client: {
    chat: { completions: skippedDefault },
  } = new OpenAI(),
} = {
  client: { chat: { completions: { create() {} } } },
};
void skippedDefault;

const {
  client: {
    chat: { completions: usedAbsentDefault },
  } = new OpenAI(),
} = {};
void usedAbsentDefault;

const {
  client: {
    chat: { completions: usedUndefinedDefault },
  } = new OpenAI(),
} = { client: undefined };
void usedUndefinedDefault;

const [
  {
    chat: { completions: arrayDefinedDefault },
  } = new OpenAI(),
] = [{ chat: { completions: { create() {} } } }];
void arrayDefinedDefault;

const [
  {
    chat: { completions: arrayUndefinedDefault },
  } = new OpenAI(),
] = [undefined];
void arrayUndefinedDefault;

const safeClient = { chat: { completions: { create() {} } } };
const {
  client: {
    chat: { completions: viaVarDefault },
  } = new OpenAI(),
} = { client: safeClient };
void viaVarDefault;

const [
  {
    client: {
      chat: { completions: nestedInArrayDefault },
    } = new OpenAI(),
  },
] = [{ client: { chat: { completions: { create() {} } } } }];
void nestedInArrayDefault;

const {
  client: {
    chat: { completions: usedVoidDefault },
  } = new OpenAI(),
} = { client: void 0 };
void usedVoidDefault;

const {
  client: {
    chat: { completions: nonVoidDefault },
  } = new OpenAI(),
} = { client: !0 };
void nonVoidDefault;

const [
  {
    chat: { completions: spreadDefault },
  } = new OpenAI(),
] = [...[], { chat: { completions: { create() {} } } }];
void spreadDefault;

let mutableClient = {};
mutableClient = {};
const {
  client: {
    chat: { completions: mutableDefault },
  } = new OpenAI(),
} = { client: mutableClient };
void mutableDefault;

var cyclicDefined = cyclicDefined;
const {
  client: {
    chat: { completions: cyclicDefault },
  } = new OpenAI(),
} = { client: cyclicDefined };
void cyclicDefault;

const dynKey = String(Math.random());
const [
  ,
  {
    [dynKey]: dynSkip,
    client: {
      chat: { completions: sparseAndDynDefault },
    } = new OpenAI(),
    ...restSkip
  },
] = [{}, { client: { chat: { completions: { create() {} } } } }];
void dynSkip;
void sparseAndDynDefault;
void restSkip;

function pickDynamicSdk(key, extra) {
  const {
    [key]: {
      chat: { completions: dynSdk },
    },
  } = { client: new OpenAI() };
  dynSdk.create({});

  const {
    [key]: {
      chat: { completions: dynLocal },
    },
  } = {
    a: 1,
    set setterOnly(v) {},
    local: { chat: { completions: { create() {} } } },
  };
  void dynLocal;

  const {
    [key]: {
      client: {
        chat: { completions: dynNestedBox },
      },
    },
  } = { box: { client: new OpenAI() } };
  void dynNestedBox;

  const {
    [key]: {
      chat: { completions: dynArrayBox },
    },
  } = { items: [{}, new OpenAI()] };
  void dynArrayBox;

  const {
    [key]: {
      chat: { completions: dynSpreadSafe },
    },
  } = { ...null, ...{ safe: 1 } };
  void dynSpreadSafe;

  const {
    [key]: {
      chat: { completions: dynSpreadUnknown },
    },
  } = { ...extra };
  void dynSpreadUnknown;

  const {
    [key]: {
      chat: { completions: dynGetter },
    },
  } = {
    get x() {
      return new OpenAI();
    },
  };
  void dynGetter;

  const dynMutatedObj = { safe: { chat: { completions: { create() {} } } } };
  dynMutatedObj.sdk = new OpenAI();
  const {
    [key]: {
      chat: { completions: dynMutated },
    },
  } = dynMutatedObj;
  void dynMutated;

  const dynLoop = { self: dynLoop };
  const {
    [key]: {
      chat: { completions: dynCyclic },
    },
  } = dynLoop;
  void dynCyclic;
}
void pickDynamicSdk;

function localUndefinedDefault() {
  const undefined = { chat: { completions: { create() {} } } };
  const {
    client: {
      chat: { completions },
    } = new OpenAI(),
  } = { client: undefined };
  return completions;
}
void localUndefinedDefault;

const [
  ...[{
    chat: { completions: restDefinedDefault },
  } = new OpenAI()]
] = [{ chat: { completions: { create() {} } } }];
void restDefinedDefault;

const [
  ...[{
    chat: { completions: restMissingDefault },
  } = new OpenAI()]
] = [];
void restMissingDefault;

const [
  restPrefixHead,
  ...[{
    chat: { completions: restAfterSpreadDefault },
  } = new OpenAI()]
] = [...[1], { chat: { completions: { create() {} } } }];
void restPrefixHead;
void restAfterSpreadDefault;

const [...restPlain] = [{ chat: { completions: { create() {} } } }];
void restPlain;

function moreDefaultEdges(paramClient, unknownArray) {
  const {
    client: {
      chat: { completions: fromParamDefault },
    } = new OpenAI(),
  } = { client: paramClient };
  void fromParamDefault;

  const {
    client: {
      chat: { completions: fromCallDefault },
    } = new OpenAI(),
  } = { client: localUndefinedDefault() };
  void fromCallDefault;

  const [
    {
      chat: { completions: sparseIndexDefault },
    } = new OpenAI(),
  ] = [,];
  void sparseIndexDefault;

  const [
    ...[{
      chat: { completions: nonLiteralRestDefault },
    } = new OpenAI()]
  ] = unknownArray;
  void nonLiteralRestDefault;

  const [
    {
      1n: bigIntPat,
      client: {
        chat: { completions: arrayObjDefault },
      } = new OpenAI(),
    },
  ] = [{ client: { chat: { completions: { create() {} } } } }];
  void bigIntPat;
  void arrayObjDefault;

  const {
    arr: {
      [paramClient]: {
        chat: { completions: nonObjDyn },
      },
    },
  } = { arr: [1] };
  void nonObjDyn;
}
void moreDefaultEdges;

class DestructureHolder {
  static client = new OpenAI();
  static local = { chat: { completions: { create() {} } } };
}
const {
  client: { chat: { completions: fromStaticField } },
} = DestructureHolder;
fromStaticField.create({});
const {
  local: { chat: { completions: fromLocalStaticDefault } } = new OpenAI(),
} = DestructureHolder;
void fromLocalStaticDefault;
const {
  missing: { chat: { completions: fromMissingStatic } },
} = DestructureHolder;
void fromMissingStatic;

class StaticWrittenHolder {
  static client = {};
  static {
    this.client = new OpenAI();
  }
}
const {
  client: { chat: { completions: fromStaticWritten } },
} = StaticWrittenHolder;
void fromStaticWritten;
