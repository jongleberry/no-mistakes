// no-mistakes-disable-file openai-no-chat-completions -- this worker still owns the migration
import OpenAI from "openai";

const client = new OpenAI();
client.chat.completions.create({});
