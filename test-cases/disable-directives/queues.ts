// no-mistakes-disable-file other,check
const str = "// no-mistakes-disable-line check";
// no-mistakes-disable-file check
// no-mistakes-disable-next-line check,other
work(); // no-mistakes-disable-line other check
// no-mistakes-disable-next-line check
work(); // no-mistakes-disable-line check: inline
work(); // no-mistakes-disable-line check: reason
