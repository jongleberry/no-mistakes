function extra() { return ["./added"]; }
export default { projects: ["./known", ...extra()] };
