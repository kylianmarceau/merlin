//! Bounded decoded icons. A miss evicts only as many old entries as
//! needed, including cached misses. Drawing elements keep their own Arcs.

use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::sync::Arc;

use gpui::{App, RenderImage};

type Image = Option<Arc<RenderImage>>;

pub(super) struct ImageCache<K, const LIMIT: usize, const BYTES: usize> {
    entries: HashMap<K, Image>,
    order: VecDeque<K>,
    bytes: usize,
}

impl<K, const LIMIT: usize, const BYTES: usize> Default for ImageCache<K, LIMIT, BYTES> {
    fn default() -> Self {
        Self { entries: HashMap::new(), order: VecDeque::new(), bytes: 0 }
    }
}

fn bytes(image: &Image) -> usize {
    image.as_ref().and_then(|i| i.as_bytes(0)).map_or(0, <[u8]>::len)
}

impl<K: Clone + Eq + Hash, const LIMIT: usize, const BYTES: usize> ImageCache<K, LIMIT, BYTES> {
    pub(super) fn get(&self, key: &K) -> Option<&Image> {
        self.entries.get(key)
    }

    /// Lets the oldest go until no more than `most` are left.
    pub(super) fn trim(&mut self, most: usize) -> Vec<Arc<RenderImage>> {
        let mut retired = Vec::new();
        while self.entries.len() > most {
            let Some(old) = self.order.pop_front() else { break };
            if let Some(Some(image)) = self.entries.remove(&old) {
                self.bytes -= image.as_bytes(0).map_or(0, <[u8]>::len);
                retired.push(image);
            }
        }
        retired
    }

    /// Called only on a cache miss. An oversized icon can occupy one
    /// slot on its own so it won't be decoded again on every frame.
    pub(super) fn insert(&mut self, key: K, image: Image) -> Vec<Arc<RenderImage>> {
        debug_assert!(!self.entries.contains_key(&key));
        let cost = bytes(&image);
        let mut retired = Vec::new();
        while self.entries.len() >= LIMIT || self.bytes + cost > BYTES {
            let Some(old) = self.order.pop_front() else { break };
            if let Some(Some(image)) = self.entries.remove(&old) {
                self.bytes -= image.as_bytes(0).map_or(0, <[u8]>::len);
                retired.push(image);
            }
        }
        self.bytes += cost;
        self.order.push_back(key.clone());
        self.entries.insert(key, image);
        retired
    }
}

/// GPUI puts the current window back in the app after drawing. Wait
/// until then before releasing unused atlas entries across windows.
pub(super) fn retire(images: Vec<Arc<RenderImage>>, cx: &mut App) {
    if !images.is_empty() {
        cx.defer(move |cx| {
            for image in images {
                if Arc::strong_count(&image) == 1 {
                    cx.drop_image(image, None);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::artwork::bitmap;

    #[test]
    fn only_oldest_entries_leave_at_capacity_and_misses_count() {
        let mut cache = ImageCache::<_, 3, 32>::default();
        for key in 0..3 {
            cache.insert(key, None);
        }
        cache.insert(3, None);
        assert!(cache.get(&0).is_none());
        assert!((1..=3).all(|key| cache.get(&key) == Some(&None)));
    }

    #[test]
    fn trimmed_it_keeps_the_newest() {
        let mut cache = ImageCache::<_, 4, 64>::default();
        for key in 0..4 {
            cache.insert(key, bitmap(1, 1, vec![1; 4]));
        }
        assert_eq!(cache.trim(2).len(), 2);
        assert!(cache.get(&1).is_none() && cache.get(&2).is_some());
        assert_eq!(cache.bytes, 8);
    }

    #[test]
    fn pixels_are_counted_and_live_images_outlast_their_cache_entry() {
        let mut cache = ImageCache::<_, 4, 8>::default();
        let held = bitmap(1, 1, vec![1; 4]).unwrap();
        cache.insert(0, Some(held.clone()));
        cache.insert(1, bitmap(1, 1, vec![2; 4]));
        let retired = cache.insert(2, bitmap(2, 1, vec![3; 8]));
        assert_eq!(retired.len(), 2);
        assert_eq!(cache.bytes, 8);
        assert_eq!(held.as_bytes(0).unwrap(), &[1; 4]);
        cache.insert(3, bitmap(3, 1, vec![4; 12]));
        assert_eq!(cache.entries.len(), 1);
        assert_eq!(cache.bytes, 12);
        cache.insert(4, None);
        assert_eq!(cache.bytes, 0);
    }
}
