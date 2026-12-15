const apostrophe = /'/;
const cls = /[/\']+/g;
const div = a / b;
function f() { return /'/; }
// lock-reason: prevents: duplicates; writer: worker
takeLock();
