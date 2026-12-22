use std::borrow::Borrow;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::Hash;
use std::time::{Duration, Instant};

use crate::MemoryCacheConfig;

#[derive(Debug)]
struct Slot<V> {
    value: V,
    weight: usize,
    order: u64,
    expires_at: Option<Instant>,
}

#[derive(Debug)]
pub struct MemoryCache<K, V> {
    slots: HashMap<K, Slot<V>>,
    by_age: BTreeMap<u64, K>,
    by_expiry: BTreeSet<(Instant, u64)>,
    next_order: u64,
    weight: usize,
    config: MemoryCacheConfig<V>,
}

impl<K, V> MemoryCache<K, V> {
    pub fn new(config: MemoryCacheConfig<V>) -> Self {
        Self {
            slots: HashMap::new(),
            by_age: BTreeMap::new(),
            by_expiry: BTreeSet::new(),
            next_order: 0,
            weight: 0,
            config,
        }
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn weight(&self) -> usize {
        self.weight
    }
}

impl<K: Hash + Eq + Clone, V> MemoryCache<K, V> {
    pub fn get<Q>(&self, key: &Q) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        self.get_at(key, Instant::now())
    }

    pub fn insert(&mut self, key: K, value: V, ttl: Option<Duration>) {
        self.insert_at(key, value, ttl, Instant::now());
    }

    pub fn remove<Q>(&mut self, key: &Q) -> Option<V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let order = self.slots.get(key)?.order;
        self.take(order)
    }

    fn get_at<Q>(&self, key: &Q, now: Instant) -> Option<&V>
    where
        K: Borrow<Q>,
        Q: Hash + Eq + ?Sized,
    {
        let slot = self.slots.get(key)?;
        if slot.expires_at.is_some_and(|expires_at| expires_at <= now) {
            return None;
        }
        Some(&slot.value)
    }

    fn insert_at(&mut self, key: K, value: V, ttl: Option<Duration>, now: Instant) {
        self.remove(&key);
        let weight = (self.config.weigher)(&value);
        if weight <= self.config.max_weight {
            let order = self.next_order;
            self.next_order += 1;
            let expires_at = ttl.map(|ttl| now + ttl);
            if let Some(expires_at) = expires_at {
                self.by_expiry.insert((expires_at, order));
            }
            self.by_age.insert(order, key.clone());
            self.weight += weight;
            self.slots.insert(key, Slot { value, weight, order, expires_at });
        }
        self.evict(now);
    }

    fn evict(&mut self, now: Instant) {
        while let Some(&(expires_at, order)) = self.by_expiry.first()
            && expires_at <= now
        {
            self.take(order);
        }
        while self.weight > self.config.max_weight
            && let Some((&order, _)) = self.by_age.first_key_value()
        {
            self.take(order);
        }
    }

    fn take(&mut self, order: u64) -> Option<V> {
        let key = self.by_age.remove(&order)?;
        let slot = self.slots.remove(&key)?;
        if let Some(expires_at) = slot.expires_at {
            self.by_expiry.remove(&(expires_at, order));
        }
        self.weight -= slot.weight;
        Some(slot.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);
    const SECOND: Duration = Duration::from_secs(1);

    fn stored(cache: &MemoryCache<String, u32>) -> Vec<String> {
        assert_eq!(cache.by_age.len(), cache.slots.len());
        assert_eq!(cache.by_expiry.len(), cache.slots.values().filter(|slot| slot.expires_at.is_some()).count());
        assert_eq!(cache.weight, cache.slots.values().map(|slot| slot.weight).sum::<usize>());
        assert!(cache.weight <= cache.config.max_weight);
        let mut keys = cache.slots.keys().cloned().collect::<Vec<_>>();
        keys.sort();
        keys
    }

    fn value_weight(value: &u32) -> usize {
        *value as usize
    }

    #[test]
    fn test_insert() {
        let mut cache = MemoryCache::new(MemoryCacheConfig::entries(3));
        for key in ["a", "a", "b", "c"] {
            cache.insert(key.to_string(), 1, Some(MINUTE));
        }
        assert_eq!(stored(&cache), ["a", "b", "c"]);
        for index in 0..100 {
            cache.insert(format!("key{index:03}"), index, Some(MINUTE));
        }
        assert_eq!(stored(&cache), ["key097", "key098", "key099"]);

        let mut cache = MemoryCache::new(MemoryCacheConfig::entries(2));
        cache.insert("a".to_string(), 1, None);
        cache.insert("b".to_string(), 2, None);
        cache.insert("a".to_string(), 3, None);
        cache.insert("c".to_string(), 4, None);
        assert_eq!(stored(&cache), ["a", "c"]);
        assert_eq!(cache.get("a"), Some(&3));

        let now = Instant::now();
        let mut cache = MemoryCache::new(MemoryCacheConfig::entries(2));
        cache.insert_at("older".to_string(), 1, Some(MINUTE), now);
        cache.insert_at("expiring".to_string(), 2, Some(SECOND), now);
        cache.insert_at("newer".to_string(), 3, Some(MINUTE), now + 2 * SECOND);
        assert_eq!(stored(&cache), ["newer", "older"]);

        let mut cache = MemoryCache::new(MemoryCacheConfig::weighted(10, value_weight));
        cache.insert("a".to_string(), 4, None);
        cache.insert("b".to_string(), 4, None);
        cache.insert("c".to_string(), 4, None);
        assert_eq!(stored(&cache), ["b", "c"]);
        cache.insert("huge".to_string(), 11, None);
        assert_eq!(stored(&cache), ["b", "c"]);
        assert_eq!((cache.len(), cache.weight()), (2, 8));
    }

    #[test]
    fn test_get() {
        let now = Instant::now();
        let mut cache = MemoryCache::new(MemoryCacheConfig::entries(2));
        cache.insert_at("live".to_string(), 1, None, now);
        cache.insert_at("expiring".to_string(), 2, Some(SECOND), now);

        assert_eq!(cache.get_at("live", now + MINUTE), Some(&1));
        assert_eq!(cache.get_at("expiring", now), Some(&2));
        assert_eq!(cache.get_at("expiring", now + SECOND), None);
        assert_eq!(cache.get_at("missing", now), None);
    }

    #[test]
    fn test_remove() {
        let mut cache = MemoryCache::new(MemoryCacheConfig::weighted(10, value_weight));
        cache.insert("a".to_string(), 4, Some(MINUTE));
        cache.insert("b".to_string(), 5, None);

        assert_eq!(cache.remove("a"), Some(4));
        assert_eq!(cache.remove("a"), None);
        assert_eq!(stored(&cache), ["b"]);
        assert_eq!(cache.weight(), 5);
        assert_eq!(cache.remove("b"), Some(5));
        assert!(cache.is_empty());
    }
}
