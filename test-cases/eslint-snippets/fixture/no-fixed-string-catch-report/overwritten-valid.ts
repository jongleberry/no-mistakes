declare function run(): Promise<void>;
declare function logError(err: unknown): void;

// Logical assignment reads the binding before possibly writing
export async function logicalAssignReads() {
  try {
    await run();
  } catch (e) {
    e ??= new Error("fallback");
    toast.error("Failed");
  }
}

// Reading the error on the RHS while overwriting counts as using it
export async function wrapOverwriteReads() {
  try {
    await run();
  } catch (e) {
    e = new Error("wrapped", { cause: e });
    toast.error("Failed");
  }
}

// Overwritten after logging the original error
export async function loggedBeforeOverwrite() {
  try {
    await run();
  } catch (e) {
    logError(e);
    e = null;
    toast.error("Failed");
  }
}

// Normal read
export async function normalRead() {
  try {
    await run();
  } catch (e) {
    toast.error(String(e));
  }
}
