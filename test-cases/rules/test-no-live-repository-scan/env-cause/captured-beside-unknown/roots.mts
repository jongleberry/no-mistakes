export function getterRoot(): string {
  return process.env.GETTER_ROOT ?? "./tmp/getter";
}
