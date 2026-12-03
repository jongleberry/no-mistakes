import OpenAI from "openai";

function createClient() {
  return new OpenAI();
}

const client = await createClient();
client.chat.completions.create({});
createClient().chat.completions.create({});
const arrow = () => new OpenAI();
arrow().chat.completions.create({});

const factories = {
  Client: function () {
    return new OpenAI();
  },
  Local: function () {
    return { chat: { completions: { create() {} } } };
  },
};
new factories.Client().chat.completions.create({});
new factories.Local().chat.completions.create({});
const AliasCtor = factories.Client;
new AliasCtor().chat.completions.create({});

const condFlag = true;
const mixedFactories = {
  Client: condFlag ? factories.Client : factories.Local,
};
new mixedFactories.Client().chat.completions.create({});

class Holder {
  static Client = class extends OpenAI {};
}
new Holder.Client().chat.completions.create({});

new (factories.Local || factories.Client)().chat.completions.create({});

const nestedFn = {
  box: function () {
    return new OpenAI();
  },
};
new nestedFn.box.Client().chat.completions.create({});

let emptyFactory;
new emptyFactory().chat.completions.create({});

const chatFactories = {
  Chat: function () {
    return client.chat;
  },
};
const chatFromMember = new chatFactories.Chat();
chatFromMember.completions.create({});

const sdkHolders = { OpenAI };
new sdkHolders.OpenAI.default().chat.completions.create({});

let assignedCtor;
new (assignedCtor = factories.Client)().chat.completions.create({});
new (assignedCtor ||= factories.Client)().chat.completions.create({});
let localAssigned;
new (localAssigned = factories.Local)().chat.completions.create({});
