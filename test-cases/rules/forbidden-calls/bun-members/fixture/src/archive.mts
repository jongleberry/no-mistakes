const { write: save } = Bun;
await save("archive.txt", "example");

function local(Bun: { write: (value: string) => void }) {
  const { write: save } = Bun;
  save("example");
}
local({ write() {} });
