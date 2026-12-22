declare function run(): Promise<void>;

export async function suppressed() {
  try {
    await run();
  } catch (e) {
    // no-mistakes-disable-next-line no-fixed-string-catch-report
    toast.error("Suppressed line");
    toast.error("Reported");
  }

  try {
    await run();
  } catch (e) {
    // eslint-disable-next-line no-mistakes/no-fixed-string-catch-report
    toast.error("Suppressed eslint");
  }
}
