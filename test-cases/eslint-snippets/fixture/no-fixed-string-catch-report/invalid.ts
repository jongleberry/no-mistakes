import { notifyError as reportFail } from "@example/notify";
import { toast as uiToast } from "@example/ui";
import * as uiNs from "@example/ui";

const MSG = "Failed";
const DETAIL = "Please retry";
const ERROR_KEY = "error";

declare function run(): Promise<void>;

// Basic unused catch binding
export async function basic() {
  try {
    await run();
  } catch (e) {
    toast.error("Failed");
  }
}

// Optional catch binding (no param)
export async function optionalCatch() {
  try {
    await run();
  } catch {
    toast.error("Failed");
  }
}

// Empty destructured catch binding
export async function emptyDestructure() {
  try {
    await run();
  } catch ({}) {
    toast.error("Failed");
  }
}

// Multiple fixed string args, template literal, concatenation, const string
export async function stringForms() {
  try {
    await run();
  } catch (e) {
    toast.error("Failed", `Try again`);
    toast.error("Failed: " + "now");
    toast.error(MSG, `${DETAIL}!`);
  }
}

// Bracket access, const key, optional chaining, .call, .apply
export async function callForms() {
  try {
    await run();
  } catch (e) {
    toast["error"]("Failed");
    toast[ERROR_KEY]("Failed");
    toast?.error?.("Failed");
    toast.error.call(null, "Failed");
    toast.error.apply(null, ["Failed"]);
  }
}

// Wildcard callee (*.reportError)
export async function wildcardCallee() {
  try {
    await run();
  } catch (e) {
    panel.reportError("Failed");
  }
}

// Import-bound reporter without member (renamed)
export async function importedDirect() {
  try {
    await run();
  } catch (e) {
    reportFail("Failed");
  }
}

// Import-bound reporter with member (renamed + namespace + aliased namespace member)
const showNsToast = uiNs.toast.error;
export async function importedMember() {
  try {
    await run();
  } catch (e) {
    uiToast.error("Failed");
    uiNs.toast.error("Failed");
    showNsToast("Failed");
  }
}

// Immutable const alias & destructure of reporter
const showToast = toast.error;
const { error: destructuredError } = toast;
export async function aliased() {
  try {
    await run();
  } catch (e) {
    showToast("Failed");
    destructuredError("Failed");
  }
}

// Shadowed inner parameter does NOT count as using outer catch binding
export async function shadowedInner() {
  try {
    await run();
  } catch (e) {
    toast.error("Failed");
    const helper = (e: Error) => e.message;
    helper(new Error("other"));
  }
}

// Type-only reference does NOT count as using the caught error
export async function typeOnlyUse() {
  try {
    await run();
  } catch (e) {
    type Caught = typeof e;
    const label: Caught extends unknown ? string : never = "x";
    void label;
    toast.error("Failed");
  }
}

// Code inside catch after return / throw and inside finally block
export async function afterExitAndFinally() {
  try {
    await run();
  } catch (e) {
    return;
    toast.error("Unreachable");
  }
}

export async function innerFinally() {
  try {
    await run();
  } catch (e) {
    try {
      cleanup();
    } finally {
      toast.error("Failed");
    }
  }
}

// Nested catch clause checked independently
export async function nestedCatch() {
  try {
    await run();
  } catch (outer) {
    try {
      cleanup();
    } catch (inner) {
      toast.error("Inner failed");
    }
    throw outer;
  }
}

declare function cleanup(): void;
