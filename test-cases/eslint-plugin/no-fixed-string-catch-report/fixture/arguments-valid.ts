export function save(fallback: string) {
  try {
    run();
  } catch (e) {
    toast.error(e);
  }
  try {
    run();
  } catch (e) {
    toast.error(e.message);
  }
  try {
    run();
  } catch (e) {
    toast.error("Failed", { cause: e });
  }
  try {
    run();
  } catch (e) {
    toast.error(`Failed: ${String(e)}`);
  }
  try {
    run();
  } catch (e) {
    const message = describe(e);
    toast.error(message);
  }
  try {
    run();
  } catch (e) {
    log(e);
    toast.error(fallback);
    toast.error(...parts);
    toast.error();
    toast.info("Failed");
    toast.error(e ? "Failed" : "Stopped");
    items.forEach(() => toast.error("Failed"));
  }
}
