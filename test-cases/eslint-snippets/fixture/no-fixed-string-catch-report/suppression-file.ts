// no-mistakes-disable-file no-fixed-string-catch-report
declare function run(): Promise<void>;

export async function ignored() {
  try {
    await run();
  } catch (e) {
    toast.error("Failed");
  }
}
