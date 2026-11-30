import OpenAI from "openai";
import Anthropic from "@anthropic-ai/sdk";

const client = new OpenAI();
const other = new Anthropic();
let chat = client.chat;
chat = other.chat;
chat.completions.create({});
