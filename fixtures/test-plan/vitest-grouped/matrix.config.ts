export default { test: { projects: [
  { test: { name: "p0", include: ["probe/(a|b).ts"] } },
  { test: { name: "p1", include: ["probe/+(a|b).ts"] } },
  { test: { name: "p2", include: ["probe/*(a|b).ts"] } },
  { test: { name: "p3", include: ["probe/?(a|b).ts"] } },
  { test: { name: "p4", include: ["probe/@(a|b).ts"] } },
  { test: { name: "p5", include: ["probe/!(a|b).ts"] } },
  { test: { name: "p6", include: ["probe/+(a|@(b|c)).ts"] } },
  { test: { name: "p7", include: ["probe/{a,b}?(c).ts"] } },
  { test: { name: "p8", include: ["src/**/(*.)+(spec|test).+(ts|js)"] } },
  { test: { name: "p9", include: ["probe/(a).ts"] } },
  { test: { name: "p10", include: ["probe/!(a)*.ts"] } },
  { test: { name: "p11", include: ["probe/{a,@(b|c)}.ts"] } },
] } }
