import OpenAI from "openai";
const api = new OpenAI();
export async function example() {
  await api.models.list();
}
