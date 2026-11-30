import fileClient from "file:./openai.js";
import absClient from "/opt/openai.js";

fileClient.chat.completions.create();
absClient.chat.completions.create();
