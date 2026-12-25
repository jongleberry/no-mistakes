/* no-mistakes-disable-next-line complexity: a block comment does not work here */
pub fn pick(open: bool) -> u32 {
    if open { 1 } else { 2 }
}
/*
 * Write `no-mistakes-disable-next-line complexity: reason` above a function.
 * no-mistakes-disable-next-line complexity: a longer block is documentation
 */
// no-mistakes-disable-next-line complexity: two states
pub fn choose(open: bool) -> u32 {
    if open { 3 } else { 4 }
}
pub fn one() -> u32 { 1 } /* no-mistakes-disable-next-line duplication: shares its line with code */
/* no-mistakes-disable-next-line complexty: misspelled */
pub fn two() -> u32 { 2 }
// no-mistakes-disable-next-line duplication, complexty: the second name of a list is misspelled
pub fn three() -> u32 { 3 }
