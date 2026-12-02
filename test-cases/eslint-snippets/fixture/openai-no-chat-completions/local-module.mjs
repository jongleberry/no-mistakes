import { client } from "./client.mjs";
import { client as subpathClient } from "#sdk-client";

client.chat.completions.create();
subpathClient.chat.completions.create();
