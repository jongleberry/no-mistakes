use super::{chain_location, Location, LocatorArg, LocatorChain};
use crate::test_flow::evaluate::Runtime;

pub(in crate::test_flow::evaluate) enum LocatorReceiver {
    Page(u32),
    Locator(Location),
    FrameLocator(Location),
}

pub(in crate::test_flow::evaluate) trait LocatorValue:
    Sized
{
    fn as_locator_receiver(&self) -> Option<LocatorReceiver>;
    fn as_locator_arg(&self) -> Option<LocatorArg>;
    fn from_locator_chain(chain: LocatorChain) -> Self;
}

macro_rules! impl_locator_value {
    ($ty:ty) => {
        impl $crate::test_flow::evaluate::locator::LocatorValue for $ty {
            fn as_locator_receiver(
                &self,
            ) -> Option<$crate::test_flow::evaluate::locator::LocatorReceiver> {
                match self {
                    Self::Page(page) => Some(
                        $crate::test_flow::evaluate::locator::LocatorReceiver::Page(*page),
                    ),
                    Self::Locator(loc) => Some(
                        $crate::test_flow::evaluate::locator::LocatorReceiver::Locator(loc.clone()),
                    ),
                    Self::FrameLocator(loc) => Some(
                        $crate::test_flow::evaluate::locator::LocatorReceiver::FrameLocator(
                            loc.clone(),
                        ),
                    ),
                    _ => None,
                }
            }
            fn as_locator_arg(&self) -> Option<$crate::test_flow::evaluate::locator::LocatorArg> {
                match self {
                    Self::Number(index) => Some(
                        $crate::test_flow::evaluate::locator::LocatorArg::Number(*index),
                    ),
                    Self::Text(text) => Some(
                        $crate::test_flow::evaluate::locator::LocatorArg::Text(text.clone()),
                    ),
                    _ => None,
                }
            }
            fn from_locator_chain(
                chain: $crate::test_flow::evaluate::locator::LocatorChain,
            ) -> Self {
                match chain {
                    $crate::test_flow::evaluate::locator::LocatorChain::Locator(loc) => {
                        Self::Locator(loc)
                    }
                    $crate::test_flow::evaluate::locator::LocatorChain::FrameLocator(loc) => {
                        Self::FrameLocator(loc)
                    }
                }
            }
        }
    };
}
pub(in crate::test_flow::evaluate) use impl_locator_value;
impl_locator_value!(Runtime<'_>);

pub(in crate::test_flow::evaluate) fn chain<T: LocatorValue>(
    receiver: &T,
    method: &str,
    args: &[T],
) -> Option<T> {
    let (location, is_locator, is_frame) = match receiver.as_locator_receiver()? {
        LocatorReceiver::Page(page) => (Location::root(page), false, false),
        LocatorReceiver::Locator(loc) => (loc, true, false),
        LocatorReceiver::FrameLocator(loc) => (loc, false, true),
    };
    let arg = match args {
        [single] => single.as_locator_arg(),
        _ => None,
    };
    chain_location(location, is_locator, is_frame, method, args.is_empty(), arg)
        .map(T::from_locator_chain)
}
