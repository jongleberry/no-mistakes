import { request, refresh } from "../helpers";
setTimeout(() => request(), 100);
window.setTimeout(function () { fetch("/window"); }, 100);
globalThis["setTimeout"](() => fetch("/computed"), 100);
function tick() { setTimeout(tick, 100); }
const local = () => fetch("/local");
setTimeout(local, 100);
setTimeout(refresh, 100);
let state = false;
setTimeout(() => { state = true; }, 100);
fetch("/outside");
function shadow(setTimeout) { setTimeout(() => fetch("/shadow"), 1); }
function dynamic(callback) { setTimeout(callback, 100); }
setTimeout(() => {}, 100, () => fetch("/extra"));
