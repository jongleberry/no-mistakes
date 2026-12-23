import createUser from "./users";
const makeUser = createUser;
function createAccount() {}
const makeAccount = createAccount;
let mutable = 1;
const mutableAlias = mutable;
export function read(param: number) {
  const paramAlias = param;
  return paramAlias;
}
