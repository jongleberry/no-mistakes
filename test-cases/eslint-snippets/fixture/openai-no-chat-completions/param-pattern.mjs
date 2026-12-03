import OpenAI from "openai";

function use({
  chat: { completions },
}) {
  return completions.create({});
}

function useDefault({
  chat: { completions },
} = {}) {
  return completions.create({});
}

function fromSdk({
  chat: { completions },
} = new OpenAI()) {
  return completions.create({});
}

const arrow = ({
  chat: { completions },
}) => completions.create({});

const methods = {
  send({
    chat: { completions },
  }) {
    return completions.create({});
  },
};

function restParam({
  ...rest
}) {
  return rest.chat.completions.create({});
}

const transcript = { chat: { completions: { create() {} } } };
const {
  chat: { completions: local },
} = transcript;
local.create();

function named({ responses }) {
  return responses.create({});
}

function useArray([{ chat: { completions } }]) {
  return completions.create({});
}
