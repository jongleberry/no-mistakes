export async function loadDynamic(target: string) {
  return import(target);
}
