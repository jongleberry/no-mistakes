const options = flag ? { resource: 'email' } : {};
options.text = build();
client.query(options);
