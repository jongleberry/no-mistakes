import { discard } from "./native-cache-discard.mts";

// Only a known cache layout may select paths for recursive removal.
export async function discardLinuxCache(kind) {
  if (kind === "linux") return discard(process.env, { inputs: "linux-cargo-inputs" });
  throw new Error("Expected linux for workspace cache cleanup");
}

if (import.meta.main) await discardLinuxCache(process.argv[2]);
