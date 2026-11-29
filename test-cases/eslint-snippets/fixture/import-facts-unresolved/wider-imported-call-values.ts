import send from "@example/transport";
import { otherAgent } from "@example/agents";
import * as agentNs from "@example/agents";

declare const request: unknown;

const aliasOther = otherAgent;
const seqOther = (0, require("@example/agents").otherAgent);
var varOther = require("@example/agents").otherAgent;
let letOther = require("@example/agents").otherAgent;

export async function runCalls() {
  await send(request, { agent: aliasOther() });
  await send(request, { agent: require("@example/agents")() });
  await send(request, { agent: seqOther() });
  await send(request, { agent: (0, agentNs).otherAgent() });
  await send(request, { agent: (0, otherAgent)() });
  await send(request, { agent: varOther() });
  await send(request, { agent: letOther() });
}
