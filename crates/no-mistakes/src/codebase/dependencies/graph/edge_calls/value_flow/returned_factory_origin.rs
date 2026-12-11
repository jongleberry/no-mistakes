fn with_factory_origin(factory: Option<(String, String)>, result: FlowValue) -> FlowValue {
    result.map_executor(|result| match (factory, result) {
        (Some(origin), FlowValue::Promise(inner)) => {
            FlowValue::Promise(Box::new(with_factory_origin(Some(origin), *inner)))
        }
        (
            Some(origin),
            FlowValue::Returned {
                mut factory,
                executor,
                receiver,
            },
        ) => {
            factory.retain(|previous| previous != &origin);
            factory.insert(0, origin);
            FlowValue::Returned {
                factory,
                executor,
                receiver,
            }
        }
        (
            Some(factory),
            executor @ (FlowValue::Callable { .. }
            | FlowValue::Bound { .. }
            | FlowValue::Target(_)
            | FlowValue::Unknown),
        ) => FlowValue::Returned {
            factory: vec![factory],
            executor: Box::new(executor),
            receiver: None,
        },
        (Some(factory), executor @ (FlowValue::Object { .. } | FlowValue::Array { .. })) => {
            FlowValue::Provenance {
                executor: Box::new(executor),
                typed: Vec::new(),
                members: Vec::new(),
                receiver_factories: vec![factory],
            }
        }
        (_, result) => result,
    })
}
