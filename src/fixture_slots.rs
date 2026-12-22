//! Physical moving-head inventory, shared by spawn and head synchronization.
//! Every beam pivot owns exactly one matching decorative moving-head body.
pub(crate) const ROW_COUNTS: [usize; 3] = [16, 8, 12];
pub(crate) const COUNT: usize = ROW_COUNTS[0] + ROW_COUNTS[1] + ROW_COUNTS[2];
pub(crate) fn row(index: usize) -> Option<u8> {
    if index < ROW_COUNTS[0] {Some(0)}
    else if index < ROW_COUNTS[0] + ROW_COUNTS[1] {Some(1)}
    else if index < COUNT {Some(2)}
    else {None}
}


/// Slots are sparse and keyed by fixture ID, not ECS iteration order.
/// Missing pivots leave their head untouched instead of impersonating an
/// identity rotation. No heap allocation, entity lookup or new draw.
pub(crate) struct Slots<T: Copy>([Option<T>; COUNT]);

impl<T: Copy> Default for Slots<T> {
    fn default() -> Self {
        Self([None; COUNT])
    }
}

impl<T: Copy> Slots<T> {
    pub fn insert(&mut self, index: usize, value: T) {
        if let Some(slot) = self.0.get_mut(index) {
            *slot = Some(value);
        }
    }
    pub fn get(&self, index: usize) -> Option<T> {
        self.0.get(index).copied().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inventory_matches_all_three_physical_rows() {
        assert_eq!(ROW_COUNTS, [16, 8, 12]);
        assert_eq!(COUNT, 36);
        for i in 0..COUNT {
            assert_eq!(row(i), Some(if i<16{0}else if i<24{1}else{2}));
        }
        assert_eq!(row(COUNT), None);
    }

    #[test]
    fn all_heads_match_their_own_pivots_even_out_of_order() {
        let mut slots = Slots::default();
        for index in (0..COUNT).rev() {
            slots.insert(index, (index as i32, index as i32 * 3 - 9));
        }
        for index in 0..COUNT {
            assert_eq!(slots.get(index), Some((index as i32, index as i32 * 3 - 9)));
        }
        // The old [Quat; 26] dropped these ten ground-mounted fixtures.
        for index in 26..36 {
            assert!(slots.get(index).is_some());
        }
    }

    #[test]
    fn missing_and_out_of_range_pivots_never_reset_a_head() {
        let mut slots = Slots::default();
        slots.insert(35, 9);
        slots.insert(36, 10);
        slots.insert(usize::MAX, 99);
        assert_eq!(slots.get(35), Some(9));
        assert_eq!(slots.get(0), None);
        assert_eq!(slots.get(36), None);
        assert_eq!(slots.get(usize::MAX), None);
    }
}
