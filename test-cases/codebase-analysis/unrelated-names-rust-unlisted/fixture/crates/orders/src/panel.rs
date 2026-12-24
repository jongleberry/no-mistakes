use crate::tariff::Tariff;

pub fn panel(tariff: Tariff) {
    tariff.apply_tariff();
}
