using System;
using System.Linq;
using Shop;

public interface IWorker
{
    private static T Echo<T>(T input) => input;
    private Bowl Make() => new Bowl();

    public async System.Threading.Tasks.Task Run(bool flag)
    {
        Bowl? prior = null;
        var other = new Cup();
        Cup? typed = other;
        var supplied = new Bowl();

        var itemGeneric = Maker.Echo(new Bowl());
        itemGeneric.Generic();

        var itemPattern = new Bowl() switch { var value => value };
        itemPattern.Pattern();

        var itemAwaited = await new Bowl();
        itemAwaited.Awaited();

        var itemDefaultValue = default(Bowl);
        itemDefaultValue.DefaultValue();

        var itemCompound = prior += new Bowl();
        itemCompound.Compound();

        var itemOtherResult = Maker.Replace(new Bowl());
        itemOtherResult.OtherResult();

        var itemSame = Echo(new Bowl());
        itemSame.Same();

        var itemChoose = flag switch { true => new Bowl(), _ => new Bowl() };
        itemChoose.Choose();

        var itemCopy = new Bowl() with { Size = 2 };
        itemCopy.Copy();

        var itemAssign = prior = new Bowl();
        itemAssign.Assign();

        var itemCheck = checked(new Bowl());
        itemCheck.Check();

        var itemUncheck = unchecked(new Bowl());
        itemUncheck.Uncheck();

        var itemFluent = new Bowl().Configure().Configure();
        itemFluent.Fluent();

        var itemOptional = new Bowl()?.Configure();
        itemOptional.Optional();

        var itemIndex = new Bowl()[0];
        itemIndex.Index();

        var itemProperty = new Bowl().Value;
        itemProperty.Property();

        var itemOperator = new Bowl() + new Bowl();
        itemOperator.Operator();

        var itemUnary = -new Bowl();
        itemUnary.Unary();

        var itemArray = new[] { new Bowl() }[0];
        itemArray.Array();

        var itemTuple = (new Bowl(), 1).Item1;
        itemTuple.Tuple();

        var itemAnonymous = new { Item = new Bowl() }.Item;
        itemAnonymous.Anonymous();

        var itemLambda = ((Func<Bowl>)(() => new Bowl()))();
        itemLambda.Lambda();

        var itemQuery = (from b in new[] { new Bowl() } select b).First();
        itemQuery.Query();

        var itemUnknown = flag ? supplied.Value : new Bowl();
        itemUnknown.Unknown();

        var itemQualified = Maker.Create();
        itemQualified.Qualified();

        var itemNullable = Maker.TryCreate();
        itemNullable.Nullable();

        var itemCoalesceAssign = prior ??= new Bowl();
        itemCoalesceAssign.CoalesceAssign();

        var itemConditional = flag ? new Cup() : new Bowl();
        itemConditional.Conditional();

        var itemFallback = new Cup() ?? new Bowl();
        itemFallback.Fallback();

        var itemLocal = flag ? other : new Bowl();
        itemLocal.Local();

        var itemTyped = typed ?? new Bowl();
        itemTyped.Typed();

        var itemSelect = flag switch { true => new Cup(), _ => new Bowl() };
        itemSelect.Select();

        var itemInstance = this.Make();
        itemInstance.Instance();
    }
}
