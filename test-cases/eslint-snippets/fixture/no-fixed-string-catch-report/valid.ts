import { notifyError as reportFail } from "@example/notify";

declare function run(): Promise<void>;
declare function logError(err: unknown): void;
declare function getMessage(): string;

// Passing the error directly
export async function passesError() {
  try {
    await run();
  } catch (e) {
    toast.error(e instanceof Error ? e.message : "Failed");
  }
}

// Error passed as a separate argument or logged separately
export async function logsSeparately() {
  try {
    await run();
  } catch (e) {
    logError(e);
    toast.error("Failed");
  }
}

// Rethrowing the caught error
export async function rethrows() {
  try {
    await run();
  } catch (e) {
    toast.error("Failed");
    throw e;
  }
}

// Rethrowing with cause
export async function rethrowsWithCause() {
  try {
    await run();
  } catch (e) {
    toast.error("Failed");
    throw new Error("boom", { cause: e });
  }
}

// Using error inside a nested function / arrow callback
export async function usedInNestedFn() {
  try {
    await run();
  } catch (e) {
    toast.error("Failed");
    const retry = () => logError(e);
    retry();
  }
}

export async function usedInHoistedFn() {
  try {
    await run();
  } catch (e) {
    return;
    function report() {
      logError(e);
    }
    void report;
  }
}

// Non-fixed-string argument (dynamic call, variable, object, spread)
export async function dynamicArgs(reason: string, list: string[]) {
  try {
    await run();
  } catch (e) {
    toast.error(reason);
  }
  try {
    await run();
  } catch (e) {
    toast.error(getMessage());
  }
  try {
    await run();
  } catch (e) {
    toast.error("Failed", { description: "Try again" });
  }
  try {
    await run();
  } catch (e) {
    toast.error(...list);
  }
}

// Zero-argument call and non-literal .apply
export async function zeroOrOpaqueArgs(args: string[]) {
  try {
    await run();
  } catch (e) {
    toast.error();
    toast.error.apply(null, args);
  }
}

// Non-matching callee and local function shadowing an import name
function notifyError(msg: string) {
  return msg;
}
export async function unrelatedCalls() {
  try {
    await run();
  } catch (e) {
    console.warn("Failed");
    notifyError("Failed");
    reportFail(getMessage());
  }
}

// Nested function callback inside catch is not a direct catch call
export async function callbackInsideCatch(onClick: (fn: () => void) => void) {
  try {
    await run();
  } catch (e) {
    onClick(() => {
      toast.error("Clicked");
    });
  }
}

// Destructured error binding used in catch body
export async function destructuredUsed() {
  try {
    await run();
  } catch ({ message }) {
    toast.error(message);
  }
}

// Reporter calls outside a catch clause are allowed
export async function nonCatchCall() {
  toast.error("Outside catch");
}

// Mutable let binding is NOT a fixed string
let mutableMsg = "Failed";
mutableMsg = "Other";
export async function mutableString() {
  try {
    await run();
  } catch (e) {
    toast.error(mutableMsg);
  }
}
