//! A row dragged through its list: which place it would take, and which
//! folder would take it. The rest of the list makes way.

/// A row being carried. Places are numbered as the list stood when it was
/// picked up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Carried {
    /// Where it was.
    pub from: usize,
    /// The place it has now.
    pub at: usize,
    /// The folder it would drop into.
    pub into: Option<usize>,
}

/// The measures of the list it is carried through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lanes {
    pub tall: f32,
    /// How far from a row's middle it takes that row's place.
    pub place: f32,
    /// How close to a folder's middle it goes into the folder.
    pub folder: f32,
}

impl Carried {
    pub fn new(from: usize) -> Self {
        Self { from, at: from, into: None }
    }

    /// The place row `index` has while this one is carried.
    pub fn slot(self, index: usize) -> usize {
        if index == self.from {
            return self.at;
        }
        let rank = if index < self.from { index } else { index - 1 };
        if rank < self.at { rank } else { rank + 1 }
    }

    /// The row that has place `slot`, which isn't this one's.
    fn row(self, slot: usize) -> usize {
        let rank = if slot < self.at { slot } else { slot - 1 };
        if rank < self.from { rank } else { rank + 1 }
    }

    /// Its middle is `middle` down the list, whose rows are `folders` or
    /// not. Says whether anything has to move.
    pub fn follow(&mut self, middle: f32, lanes: Lanes, folders: &[bool]) -> bool {
        let before = *self;
        let held = folders.get(self.from).copied().unwrap_or_default();
        let center = |slot: usize| lanes.tall * (slot as f32 + 0.5);
        // It can go into a folder on the way past, so that gives way later.
        let edge = |row: usize| if folders[row] && !held { -lanes.folder } else { lanes.place };
        while self.at > 0 && middle < center(self.at - 1) + edge(self.row(self.at - 1)) {
            self.at -= 1;
        }
        while self.at + 1 < folders.len() && middle > center(self.at + 1) - edge(self.row(self.at + 1)) {
            self.at += 1;
        }
        let within = |row: usize| (middle - center(self.slot(row))).abs() <= lanes.folder;
        self.into = (0..folders.len()).find(|&row| row != self.from && !held && folders[row] && within(row));
        *self != before
    }

    /// The row it is put down before, in a list of `count`: none at the end.
    pub fn before(self, count: usize) -> Option<usize> {
        (self.at + 1 < count).then(|| self.row(self.at + 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LANES: Lanes = Lanes { tall: 40.0, place: 17.0, folder: 10.0 };

    /// A folder first, then four bookmarks.
    const LIST: [bool; 5] = [true, false, false, false, false];

    #[test]
    fn rows_make_way_before_it_is_over_their_middle() {
        let mut row = Carried::new(3);
        assert!(!row.follow(140.0, LANES, &LIST), "it is where it was");
        // The middle of the row above is at 100; it gives way at 117.
        assert!(!row.follow(118.0, LANES, &LIST));
        assert!(row.follow(116.0, LANES, &LIST));
        assert_eq!((row.at, row.slot(2), row.slot(3), row.slot(4)), (2, 3, 2, 4));
        // Far down in one go, it passes everything on the way.
        assert_eq!(row.before(5), Some(2));
        row.follow(190.0, LANES, &LIST);
        assert_eq!((row.at, row.slot(4), row.before(5)), (4, 3, None));
        row.follow(900.0, LANES, &LIST);
        assert_eq!(row.at, 4);
    }

    #[test]
    fn a_folder_takes_it_near_its_middle_and_gives_way_past_it() {
        let mut row = Carried::new(1);
        row.follow(29.0, LANES, &LIST);
        assert_eq!((row.at, row.into), (1, Some(0)));
        row.follow(31.0, LANES, &LIST);
        assert_eq!((row.at, row.into), (1, None), "not near enough");
        row.follow(5.0, LANES, &LIST);
        assert_eq!((row.at, row.into, row.before(5)), (0, None, Some(0)), "above it");
        // Folders only change places.
        let folders = [true, true, false];
        let mut folder = Carried::new(1);
        folder.follow(20.0, LANES, &folders);
        assert_eq!((folder.at, folder.into), (0, None));
    }

    #[test]
    fn every_row_has_a_place_of_its_own() {
        for from in 0..5 {
            for at in 0..5 {
                let row = Carried { from, at, into: None };
                let mut slots: Vec<usize> = (0..5).map(|index| row.slot(index)).collect();
                for index in (0..5).filter(|&index| index != from) {
                    assert_eq!(row.row(row.slot(index)), index);
                }
                slots.sort_unstable();
                assert_eq!(slots, [0, 1, 2, 3, 4]);
            }
        }
    }
}
