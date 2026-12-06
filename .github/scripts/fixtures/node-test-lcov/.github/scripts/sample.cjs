function formatGreeting(name) {
  return `hello ${name}`;
}

function runCliGreeting(arg) {
  return formatGreeting(arg ?? "world");
}

if (require.main === module) {
  process.stdout.write(`${runCliGreeting(process.argv[2])}\n`);
}

module.exports = { formatGreeting };
