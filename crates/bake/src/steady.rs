//! Maps and sets that are walked in the same order in every run. The standard ones start from a random number, and
//! as the rounding of a sum depends on its order, two builds of one body would differ here and there.
use std::hash::{BuildHasherDefault, DefaultHasher};

pub type HashMap<K, V> = std::collections::HashMap<K, V, BuildHasherDefault<DefaultHasher>>;
pub type HashSet<K> = std::collections::HashSet<K, BuildHasherDefault<DefaultHasher>>;
