const FAILED = "Failed";

export function save() {
  try {
    run();
  } catch (e) {
    log(e);
    toast.error("Failed");
  }
  try {
    run();
  } catch (e) {
    toast.error(FAILED);
    throw e;
  }
  try {
    run();
  } catch (e) {
    if (e instanceof AbortError) return;
    toast.error(`${FAILED}!`, "Retry " + "later");
  }
  try {
    run();
  } catch {
    toast.error("Failed");
  }
}
