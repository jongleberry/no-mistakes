export function draftReply(client) {
  return client.chat.completions.create({ model: "gpt-4.1", messages: [] });
}
