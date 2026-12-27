//! Work on many pixels, split over the processor's cores.
use std::sync::Mutex;

pub fn hands() -> usize { std::thread::available_parallelism().map_or(1, |n| n.get()).min(8) }

/// Does `f` for every item; the order is open.
pub fn each<T: Send>(items: Vec<T>, f: impl Fn(T) + Sync) {
    let n = hands().min(items.len());
    if n < 2 { items.into_iter().for_each(f); return; }
    let todo = Mutex::new(items.into_iter());
    let work = || loop { let Some(i) = todo.lock().unwrap().next() else { break }; f(i); };
    std::thread::scope(|s| { for _ in 1..n { s.spawn(work); } work(); });
}
/// The same with answers, in order.
pub fn map<R: Send>(n: usize, f: impl Fn(usize) -> R + Sync) -> Vec<R> {
    let mut out: Vec<Option<R>> = (0..n).map(|_| None).collect();
    let step = n.div_ceil(hands() * 4).max(1);
    each(out.chunks_mut(step).enumerate().collect(), |(k, c)| for (i, o) in c.iter_mut().enumerate() { *o = Some(f(k * step + i)); });
    out.into_iter().flatten().collect()
}
/// Rows of a picture, a bunch at a time: `f` gets the number of the row and its bytes.
pub fn rows(px: &mut [u8], stride: usize, f: impl Fn(usize, &mut [u8]) + Sync) {
    if stride == 0 { return; }
    let bunch = (px.len() / stride).div_ceil(hands() * 4).max(1);
    each(px.chunks_mut(bunch * stride).enumerate().collect(), |(k, c)| for (i, r) in c.chunks_mut(stride).enumerate() { f(k * bunch + i, r); });
}
