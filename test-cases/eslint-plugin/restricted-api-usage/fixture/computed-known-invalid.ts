const NAME = "left-pad";
const SCOPE = "left";
const JOINED = `${SCOPE}-pad` as const;

export async function load() {
  await import("left-pad");
  require(NAME);
  await import(`left-pad`);
  require("left" + "-" + "pad");
  require(JOINED);
  await import(SCOPE + "-pad");
  require((NAME satisfies string)!);
}
