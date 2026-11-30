import OpenAI from "openai";

const client = new OpenAI();
await client.responses.create({ model: "gpt-4.1", input: "Summarize the refund policy" });
