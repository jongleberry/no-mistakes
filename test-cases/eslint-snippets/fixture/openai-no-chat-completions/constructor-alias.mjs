import OpenAI from "openai";
import Anthropic from "@anthropic-ai/sdk";

function Factory() {
  return new OpenAI();
}
const Alias = Factory;
new Alias().chat.completions.create({});

const Mid = Factory;
const Again = Mid;
new Again().chat.completions.create({});

function Foreign() {
  return new Anthropic();
}
const ForeignAlias = Foreign;
new ForeignAlias().chat.completions.create({});

function Local() {
  return {};
}
const LocalAlias = Local;
new LocalAlias().chat.completions.create({});

class Client extends OpenAI {}
const ClientAlias = Client;
new ClientAlias().chat.completions.create({});

class Plain {}
const PlainAlias = Plain;
new PlainAlias().chat.completions.create({});

const Loop = Loop;
new Loop().chat.completions.create({});

import * as sdk from "openai";

const constructorKey = "OpenAI";
const ComputedClient = sdk[constructorKey];
new ComputedClient().chat.completions.create({});
const { [constructorKey]: DestructuredClient } = sdk;
new DestructuredClient().chat.completions.create({});
