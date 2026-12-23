// A production file. Its dynamic import needs no mock when no test reaches it.
export async function loadChart() {
  const { drawChart } = await import("./chart");
  return drawChart();
}
