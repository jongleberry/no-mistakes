import { register } from "@app/lifecycle";
const reg = register;
function onStop() {}
reg(onStop);
