const transcript = {
  chat: { completions: { create() {} } },
};
transcript.chat.completions.create();
const copied = { ...transcript };
copied.chat.completions.create();
