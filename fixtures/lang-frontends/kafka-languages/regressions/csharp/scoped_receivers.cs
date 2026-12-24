using Confluent.Kafka;

class SiblingMethods
{
    void KafkaConsume(IConsumer<string, string> consumer)
    {
        consumer.Subscribe("cs.scope.method_kafka_sub");
    }

    void BusConsume(IMessageBus consumer)
    {
        consumer.Subscribe("cs.scope.method_bus_sub");
    }

    void KafkaProduce(IProducer<string, string> producer, Message<string, string> message)
    {
        producer.ProduceAsync("cs.scope.method_kafka_pub", message);
        producer.Produce("cs.scope.method_kafka_sync", message);
    }

    void BusProduce(IMessageBus producer, Message<string, string> message)
    {
        producer.ProduceAsync("cs.scope.method_bus_pub", message);
        producer.Produce("cs.scope.method_bus_sync", message);
    }
}

class SiblingClassKafka
{
    void UseLaterField()
    {
        _client.Subscribe("cs.scope.later_field_kafka");
    }

    private readonly IConsumer<string, string> _client;
}

class SiblingClassBus
{
    void UseLaterField()
    {
        _client.Subscribe("cs.scope.later_field_bus");
    }

    private readonly IMessageBus _client;
}

class ThisAndShadowing
{
    private readonly IConsumer<string, string> consumer;
    private readonly IMessageBus busField;

    void ShadowKafkaFieldWithBus(IMessageBus consumer)
    {
        consumer.Subscribe("cs.scope.shadowed_bus_param");
        this.consumer.Subscribe("cs.scope.this_kafka_field");
    }

    void ShadowBusFieldWithKafka(IConsumer<string, string> busField)
    {
        busField.Subscribe("cs.scope.kafka_param_over_bus_field");
        this.busField.Subscribe("cs.scope.this_bus_field");
    }
}

class LocalVarAndExpressions
{
    private readonly IConsumer<string, string> consumer;
    private readonly IMessageBus bus;

    public IProducer<string, string> Producer { get; }

    void TestVars(object raw, IConsumerBuilder builder, Message<string, string> message, Wrapper other)
    {
        var consumer = new CustomBus();
        consumer.Subscribe("cs.scope.var_new_bus");

        var bus = builder.Build();
        bus.Subscribe("cs.scope.var_unknown_shadows_bus");

        var castBus = (IMessageBus)raw;
        castBus.Subscribe("cs.scope.var_cast_bus");

        var asBus = raw as IMessageBus;
        asBus.Subscribe("cs.scope.var_as_bus");

        (this.consumer).Subscribe("cs.scope.paren_kafka");
        this.consumer!.Subscribe("cs.scope.bang_kafka");
        new CustomBus().Subscribe("cs.scope.direct_new_bus");
        ((CustomBus)raw).Subscribe("cs.scope.direct_cast_bus");
        (raw as CustomBus)?.Subscribe("cs.scope.direct_as_bus");
        GetConsumer().Subscribe("cs.scope.call_expr_kafka");
        other.consumer.Subscribe("cs.scope.other_member_kafka");
        Producer.ProduceAsync("cs.scope.property_producer", message);
    }

    void SequentialBlocks(object raw)
    {
        {
            IConsumer<string, string> item = GetConsumer();
            item.Subscribe("cs.scope.block1_kafka");
        }
        {
            IMessageBus item = new CustomBus();
            item.Subscribe("cs.scope.block2_bus");
        }
    }

    void StatementScopes(object raw, IMessageBus[] buses, (object, int)[] pairs, IConsumer<string, string> consumer)
    {
        using (var scoped = new CustomBus())
        {
            scoped.Subscribe("cs.scope.using_block_bus");
        }

        using var usingDecl = new CustomBus();
        usingDecl.Subscribe("cs.scope.using_decl_bus");

        for (IMessageBus consumer = new CustomBus(); ; )
        {
            consumer.Subscribe("cs.scope.for_bus");
            break;
        }

        foreach (IMessageBus consumer in buses)
        {
            consumer.Subscribe("cs.scope.foreach_bus");
        }

        foreach (var (bus, _) in pairs)
        {
            bus.Subscribe("cs.scope.foreach_tuple_shadows_bus");
        }

        {
            if (raw is IMessageBus consumer)
            {
                consumer.Subscribe("cs.scope.pattern_bus");
            }
        }

        {
            if (TryGet(out IMessageBus consumer))
            {
                consumer.Subscribe("cs.scope.out_bus");
            }
        }

        try
        {
            consumer.Subscribe("cs.scope.try_kafka");
        }
        catch (CustomBusException consumer)
        {
            consumer.Subscribe("cs.scope.catch_bus");
        }
    }

    void Declarators()
    {
        IMessageBus bus = Create(), other = Register(() => bus.Subscribe("cs.scope.bus"));
        IConsumer<string, string> stream = Create(), next = Register(() => stream.Subscribe("cs.scope.declarator"));
    }

    void SwitchScopes(object raw)
    {
        switch (raw)
        {
            case IConsumer<string, string> s:
                s.Subscribe("cs.scope.switch_stmt_kafka");
                break;
            case IMessageBus s:
                s.Subscribe("cs.scope.switch_stmt_bus");
                break;
        }

        var result = raw switch
        {
            IConsumer<string, string> e => e.Subscribe("cs.scope.switch_expr_kafka"),
            IMessageBus e => e.Subscribe("cs.scope.switch_expr_bus"),
            _ => 0,
        };
    }

    void LambdasAndLocalFns(IConsumer<string, string> consumer)
    {
        Action<IMessageBus> typed = (IMessageBus consumer) => consumer.Subscribe("cs.scope.lambda_typed_bus");
        Action<object> singleUntyped = bus => bus.Subscribe("cs.scope.lambda_untyped_single");
        Action<object, int> multiUntyped = (bus, _) => bus.Subscribe("cs.scope.lambda_untyped_multi");

        void LocalBus(IMessageBus consumer)
        {
            consumer.Subscribe("cs.scope.local_fn_bus");
        }

        consumer.Subscribe("cs.scope.outer_after_local");
    }

    void NullableDynamic(object? maybeObj, dynamic dynObj)
    {
        maybeObj?.Subscribe("cs.scope.nullable_object");
        dynObj.Subscribe("cs.scope.dynamic_receiver");
    }
}

class ConditionalAccessHolders
{
    void Produce(
        IProducer<string, string> producer,
        Holder holder,
        Message<string, string> message)
    {
        producer?.ProduceAsync("cs.scope.conditional_simple", message);
        holder?.Producer?.ProduceAsync("cs.scope.conditional_twice", message);
        holder?.Producer.ProduceAsync("cs.scope.conditional_once", message);
    }
}

class PrimaryWorker(IConsumer<string, string> consumer)
{
    void Run()
    {
        consumer.Subscribe("cs.scope.primary_ctor_kafka");
    }
}

record PrimaryBus(IMessageBus consumer)
{
    void Run()
    {
        consumer.Subscribe("cs.scope.primary_record_bus");
    }
}

class DerivedWorker : BaseWorker
{
    void Run()
    {
        InheritedConsumer.Subscribe("cs.scope.inherited_ident");
        this.InheritedConsumer.Subscribe("cs.scope.inherited_this");
    }
}
