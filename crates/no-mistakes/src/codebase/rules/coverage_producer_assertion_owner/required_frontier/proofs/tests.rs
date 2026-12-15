use super::*;

fn outcome(assertion: bool, unresolved_members: bool, uncertain_from_memo: bool) -> Outcome {
    Outcome {
        assertion,
        unresolved_members,
        uncertain_from_memo,
        ..Outcome::default()
    }
}

#[test]
fn dropped_direct_alternative_does_not_leave_table_cap_unresolved() {
    let mut proofs = MemberProofs::default();
    let alt_owner = proofs.add(NodeId::module("alt_owner"));
    let dropped_alt = proofs.add(NodeId::module("dropped_alt"));
    let broken_req = proofs.add(NodeId::module("broken_req"));
    let clean_unresolved_alt = proofs.add(NodeId::module("clean_unresolved_alt"));

    proofs.current = 0;
    proofs.record(&outcome(false, false, false));
    proofs.require(alt_owner);

    proofs.current = alt_owner;
    proofs.record(&outcome(true, false, false));
    proofs.require_group(
        ObligationKind::DirectContracts,
        vec![dropped_alt, clean_unresolved_alt],
    );

    proofs.current = dropped_alt;
    proofs.record(&outcome(false, true, false));
    proofs.require(broken_req);

    proofs.current = broken_req;
    proofs.record(&outcome(false, false, false));

    proofs.current = clean_unresolved_alt;
    proofs.record(&outcome(false, false, true));

    let verdicts = proofs.solve_verdicts();
    assert_eq!(verdicts[broken_req], Verdict::Missing);
    assert_eq!(verdicts[dropped_alt], Verdict::Missing);
    assert_eq!(verdicts[clean_unresolved_alt], Verdict::Unresolved);
    assert_eq!(verdicts[alt_owner], Verdict::Proven);
    assert_eq!(verdicts[0], Verdict::Proven);

    // An unresolved required member keeps the root Unresolved rather than Missing or Proven.
    let mut unresolved_proofs = MemberProofs::default();
    let branch = unresolved_proofs.add(NodeId::module("branch"));
    unresolved_proofs.current = 0;
    unresolved_proofs.record(&outcome(false, false, false));
    unresolved_proofs.require(branch);
    unresolved_proofs.current = branch;
    unresolved_proofs.record(&outcome(false, true, false));
    assert_eq!(unresolved_proofs.solve_verdicts(), vec![Verdict::Unresolved, Verdict::Unresolved]);
}
