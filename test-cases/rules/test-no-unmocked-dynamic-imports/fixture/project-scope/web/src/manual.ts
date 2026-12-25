// No runner config and no default test name matches this file.
export async function draw() {
  const { drawChart } = await import("./chart");
  return drawChart();
}
