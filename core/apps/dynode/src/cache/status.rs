use strum::{AsRefStr, IntoStaticStr};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, AsRefStr, IntoStaticStr)]
#[strum(serialize_all = "snake_case")]
pub(crate) enum CacheStatus {
    Hit,
    Miss,
    Partial,
}
