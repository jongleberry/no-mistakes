const { spawn } = require("node:child_process");
const { once } = require("node:events");
const settings = require("./payload.json");

function chunk(prefix, index) {
  const header = Buffer.from(`${prefix}:${String(index).padStart(4, "0")}:`);
  const value = Buffer.alloc(settings.chunkBytes, prefix === settings.stdoutPrefix ? 0x53 : 0x45);
  header.copy(value);
  return value;
}

async function emit(stream, prefix) {
  for (let index = 0; index < settings.chunks; index++) {
    if (!stream.write(chunk(prefix, index))) await once(stream, "drain");
  }
}

async function main() {
  if (process.argv[2] === "stderr") return emit(process.stderr, settings.stderrPrefix);

  // Windows pipe writes are synchronous. A blocked stdout must not prevent
  // the independent stderr producer from starting or finishing.
  const writer = spawn(process.execPath, [__filename, "stderr"], {
    stdio: ["ignore", "ignore", "inherit"],
  });
  const closed = once(writer, "close");
  await emit(process.stdout, settings.stdoutPrefix);
  const [code, signal] = await closed;
  if (code !== 0) throw new Error(`stderr writer exited with ${signal ?? code}`);
}

main().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
