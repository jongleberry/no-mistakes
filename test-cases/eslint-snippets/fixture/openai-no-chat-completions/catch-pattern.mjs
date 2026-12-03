try {
  work();
} catch ({
  chat: { completions },
}) {
  completions.create({});
}

try {
  work();
} catch ({
  message,
}) {
  use(message);
}
