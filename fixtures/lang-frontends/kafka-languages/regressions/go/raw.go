package mail
func raw() {
    _ = Writer{Topic: `raw.go.publish`}
    _ = `C:\\`
    _ = `C:\`
    consumer.SubscribeTopics([]string{`raw.go.consume`, `^ghost.*`, `ghost.*`, ``, `ghost,split`}, nil)
    consumer.SubscribeTopics([]string{`ghost.
multiline`}, nil)
    _ = Writer{Topic: `ghost.prefix` + suffix}
    _ = Writer{Topic: `ghost.slice`[offset:]}
    _ = Writer{Topic: configuredTopic}
    _ = Writer{Topic: ``}
    _ = Writer{Metadata: struct{ Topic string }{Topic: "ghost.nested"}}
    _ = Writer{Label: "escaped \"Topic: ghost.quoted\""}
    _ = Writer{Topic: `ghost.
multiline`}
    _ = `consumer.SubscribeTopics([]string{
consumer.SubscribeTopics([]string{
consumer.SubscribeTopics([]string{"ghost"}, nil)`
}
