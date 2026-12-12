import { discard } from "./native-cache-discard.mts";

// Only the two known cache layouts may select paths for recursive removal.
export async function discardLinuxCache(kind) {
  if (kind === "linux") return discard(process.env, { inputs: "linux-cargo-inputs" });
  if (kind === "consumer-check") {
    return discard(process.env, {
      profile: "consumer-check",
      inputs: "consumer-check-cargo-inputs",
    });
  }
  throw new Error("Expected linux or consumer-check for workspace cache cleanup");
}

if (import.meta.main) await discardLinuxCache(process.argv[2]);
