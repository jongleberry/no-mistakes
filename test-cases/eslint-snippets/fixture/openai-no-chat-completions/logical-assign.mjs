import OpenAI from "openai";

let client = new OpenAI();
(client ||= {}).chat.completions.create();
(client &&= new OpenAI()).chat.completions.create();
(client ??= new OpenAI()).chat.completions.create();

let plain = null;
(plain = new OpenAI()).chat.completions.create();
