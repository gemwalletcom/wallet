#[derive(Debug)]
pub struct MemoryCacheConfig<V> {
    pub(crate) max_weight: usize,
    pub(crate) weigher: fn(&V) -> usize,
}

impl<V> MemoryCacheConfig<V> {
    pub fn entries(max_entries: usize) -> Self {
        Self { max_weight: max_entries, weigher: count_one }
    }

    pub fn weighted(max_weight: usize, weigher: fn(&V) -> usize) -> Self {
        Self { max_weight, weigher }
    }
}

fn count_one<V>(_: &V) -> usize {
    1
}
