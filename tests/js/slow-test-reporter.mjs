// Run in the coordinator so a busy worker cannot delay an armed timer.
export default class SlowTestReporter {
  timers = new Map();

  onTestCaseReady(test) {
    const timer = setTimeout(() => {
      console.error(`Still running after 5s: ${test.module.relativeModuleId} > ${test.fullName}`);
    }, 5_000);
    this.timers.set(test.id, timer.unref());
  }

  onTestCaseResult(test) {
    clearTimeout(this.timers.get(test.id));
    this.timers.delete(test.id);
  }
}
