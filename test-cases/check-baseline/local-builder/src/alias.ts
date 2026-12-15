function build() { return process.env.SQL; }
const built = build();
client.query(built);
