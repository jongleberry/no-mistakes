export type Ballot = {
  choice: import("@/http/elections").VoteChoice;
};

export async function loadClear() {
  const elections = await import("../http/elections");
  return elections.clearVote();
}
