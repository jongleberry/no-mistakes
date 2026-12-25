export function formatDay(day: Date) {
  return day.toISOString().slice(0, 10);
}
