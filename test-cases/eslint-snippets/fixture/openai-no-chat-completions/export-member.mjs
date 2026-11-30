import { chat } from "openai";
import { chat as foreign } from "@anthropic-ai/sdk";

chat.completions.create({});
foreign.completions.create({});
