rack[`unseal`]();
const { [`unseal`]: _release } = rack;
rack[`un\x73eal`]();
rack[`un${suffix}`]();
const { [`un${suffix}`]: _dynamic } = rack;
rack[`seal`]();
rack[`unseal`] = fake;
delete rack[`unseal`];
