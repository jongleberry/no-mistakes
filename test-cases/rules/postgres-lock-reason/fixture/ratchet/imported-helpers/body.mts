export const first = "SELECT reserveJob(1)"; const second = "SELECT reserveJob(1)";
export { second };
export default second;

export function applicationName() {
  return "worker";
}

export const { scope } = { scope: "jobs" };
export declare const deploymentLabel: string;
