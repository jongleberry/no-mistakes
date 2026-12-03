import OpenAI from "openai";

function createClient(flag) {
  if (flag) return new OpenAI();
  return JSON.parse("{}");
}

createClient(true).chat.completions.create({});

function both(flag) {
  if (flag) return new OpenAI();
  return new OpenAI();
}

both(true).chat.completions.create({});

function bare(flag) {
  if (flag) return;
  return new OpenAI();
}

bare(false).chat.completions.create({});
