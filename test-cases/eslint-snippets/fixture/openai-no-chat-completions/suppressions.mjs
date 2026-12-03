import OpenAI from "openai";

const client = new OpenAI();
// no-mistakes-disable-next-line openai-no-chat-completions -- this worker still owns the migration
client.chat.completions.create({});
client.chat.completions.create({}); // no-mistakes-disable-line openai-no-chat-completions -- this worker still owns the migration
client.chat.completions.create({});
