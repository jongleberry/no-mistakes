declare function run(): Promise<void>;
declare const items: unknown[];
declare const holder: { e: unknown };

// Direct overwrite of caught error binding
export async function directOverwrite() {
  try {
    await run();
  } catch (e) {
    e = null;
    toast.error("Failed");
  }
}

// Destructuring assignment overwrite of caught error binding
export async function destructureOverwrite() {
  try {
    await run();
  } catch (e) {
    ({ e } = holder);
    toast.error("Failed");
  }
}

// Overwriting a destructured catch parameter
export async function destructuredParamOverwrite() {
  try {
    await run();
  } catch ({ message }) {
    message = "replaced";
    toast.error("Failed");
  }
}

// for..of assignment target overwrite
export async function forOfOverwrite() {
  try {
    await run();
  } catch (e) {
    for (e of items) {
      toast.error("Failed");
    }
  }
}
