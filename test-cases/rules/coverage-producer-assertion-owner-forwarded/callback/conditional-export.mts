function strictCheck() {}
function looseCheck() {}
declare const strict: boolean
export const check = strict ? strictCheck : looseCheck
