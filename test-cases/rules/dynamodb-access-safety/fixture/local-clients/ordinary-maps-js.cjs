function loadRows(rows) {
  const byId = new Map(rows);
  byId.get("r1").update({ ok: true });
  byId.get("r1").query("active");
  return byId;
}

const wrap = (x) => x;
function useRepo(repo, bus) {
  wrap(repo).get("id-1");
  wrap(repo).update("id-1", {});
  wrap(bus).send({ event: "ok" });
}

module.exports = { loadRows, useRepo };
