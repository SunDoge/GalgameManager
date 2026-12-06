use std::cmp::Reverse;

use crate::catalog::Game;

#[derive(Default)]
pub(in crate::ui) struct LibraryOrder {
    sort: usize,
    indices: Vec<usize>,
}

impl LibraryOrder {
    pub(in crate::ui) fn sorted(&mut self, sort: usize, games: &[Game]) -> Option<&[usize]> {
        if !(1..=3).contains(&sort) {
            return None;
        }
        if self.sort != sort {
            self.indices.clear();
            self.indices.extend(0..games.len());
            match sort {
                1 => self
                    .indices
                    .sort_by(|&a, &b| games[a].name.cmp(&games[b].name)),
                2 => self
                    .indices
                    .sort_by(|&a, &b| games[b].last_played_time.cmp(&games[a].last_played_time)),
                _ => self
                    .indices
                    .sort_by_key(|&index| Reverse(games[index].use_time)),
            }
            self.sort = sort;
        }
        Some(&self.indices)
    }

    // Call when the catalog's game order, membership, or sort fields change.
    pub(in crate::ui) fn invalidate(&mut self) {
        self.sort = 0;
    }
}
