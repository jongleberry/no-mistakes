export function pickGrove() {
  return "/grove";
}
export function pickDock() {
  return "/dock";
}
pickDock = () => "/pier";
export const pickCove = () => `/cove/${Date.now()}`;
export const checkPass = () => async (_, next) => next();
