public struct Original {}
public typealias Alias = Original

public struct Envelope<Value> {}
public struct Payload {}
public typealias Message = Envelope<Payload>
