export function send(chat) {
  const { completions } = chat;
  return completions.create({});
}

const transcript = { completions: { create() {} } };
const { completions: local } = transcript;
local.create();
