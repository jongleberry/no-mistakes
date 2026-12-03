function createClient() {
  return { chat: { completions: { create() {} } } };
}

createClient().chat.completions.create();
const empty = () => {};
empty().chat.completions.create();
