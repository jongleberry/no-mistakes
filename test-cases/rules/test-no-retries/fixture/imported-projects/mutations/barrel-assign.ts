import { unmodifiedProjects } from "../src/pushed-projects-clean";
let alias = unmodifiedProjects;
alias[0] = { test: { name: "extra", retry: 2 } };
export { unmodifiedProjects } from "../src/pushed-projects-clean";
