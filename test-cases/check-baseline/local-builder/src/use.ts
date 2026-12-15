function build() { return process.env.SQL; }
client.query(build());
const label = "display label";
client.query(label);
