function formatGreeting(name) {
  return `hello ${name}`;
}

function runCliGreeting(arg) {
  return formatGreeting(arg ?? "world");
}

if (import.meta.main) {
  process.stdout.write(`${runCliGreeting(process.argv[2])}\n`);
}

export { formatGreeting };
