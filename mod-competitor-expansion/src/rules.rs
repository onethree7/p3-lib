//! Who founds the next trading office, and where, and which shipyard gets an order.
//!
//! The values and the rating of the offices are those of the office event at `0x4de4f0`. What differs
//! from it is noted at the item in question.

/// A competitor needs more than this much gold per office he already owns (`0x4de515`).
pub const MIN_GOLD_PER_OFFICE: i32 = 40_000;

/// A facility counts for the rating of a town above this output (`0x4de6d2`). 1024 is normal output.
pub const EFFECTIVE_OUTPUT: u16 = 1000;

/// Rating points per effective facility (`0x4de6d9`).
const POINTS_PER_FACILITY: u32 = 1000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Competitor {
    pub merchant: u16,
    pub gold: i32,
    /// Town index of every office he owns.
    pub offices: Vec<u8>,
}

impl Competitor {
    /// Gold per office, or all of it without an office. The original compares unsigned and
    /// therefore takes a competitor in debt for the richest of all.
    fn wealth(&self) -> i32 {
        self.gold / self.offices.len().max(1) as i32
    }
}

/// What the rating of a town is made of.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Town {
    pub market_open: bool,
    /// Offices in the town, no matter whose.
    pub offices: u32,
    /// Workers and jobs in all businesses except the player's.
    pub workers: u32,
    pub jobs: u32,
    pub effective_facilities: u32,
}

impl Town {
    /// The more a town can produce and the fewer offices it has, the better. 0 rules it out.
    pub fn rating(&self) -> u32 {
        // Businesses that find no workers do not need another employer next to them (`0x4de6a1`).
        let understaffed = self.jobs > 0 && self.workers / 7 < self.jobs / 10;
        if !self.market_open || understaffed {
            return 0;
        }
        self.effective_facilities * POINTS_PER_FACILITY / self.offices.max(1)
    }
}

/// Picks merchant and town for the next office.
///
/// The competitor with the most gold per office goes first and takes the best rated town in which
/// he has no office yet. If there is none for him, it is the next competitor's turn.
///
/// The original skips competitors with six offices and picks the town without asking whether he is
/// already there. In that case nothing happens, and the next event makes the same choice again.
/// Ties are resolved as in the original: the highest merchant index and the lowest town index win.
pub fn next_office(competitors: &[Competitor], towns: &[Town]) -> Option<(u16, u8)> {
    let mut candidates: Vec<&Competitor> = competitors.iter().filter(|c| c.wealth() > MIN_GOLD_PER_OFFICE).collect();
    candidates.sort_by_key(|c| std::cmp::Reverse((c.wealth(), c.merchant)));

    candidates.into_iter().find_map(|competitor| {
        (0u8..)
            .zip(towns)
            .filter(|(index, town)| town.rating() > 0 && !competitor.offices.contains(index))
            .max_by_key(|(index, town)| (town.rating(), std::cmp::Reverse(*index)))
            .map(|(index, _)| (competitor.merchant, index))
    })
}

/// Ship types as the game numbers them: 0 Schnigge, 1 Kraier, 2 Kogge, 3 Holk.
const KRAIER: u32 = 1;

/// Picks the town and the ship type for an order.
///
/// `queue_end` tells when a yard would start with a ship of this type: `Some(0)` if it is free,
/// otherwise the time at which its queue ends, and `None` if it does not take the order.
///
/// Goes through the towns as the original does, from the home town on and once around. If no free
/// yard takes the planned type, the next smaller one is tried, but nothing below a Kraier. Only if
/// no yard is free for any of them, the ship has to wait where the queue ends first.
///
/// The original takes the first yard with the materials, no matter how many ships are waiting there.
pub fn next_yard(home: u32, towns: u32, planned: u32, mut queue_end: impl FnMut(u32, u32) -> Option<u32>) -> Option<(u32, u32)> {
    let mut occupied = None;
    for ship_type in (planned.min(KRAIER)..=planned).rev() {
        let first = (0..towns)
            .map(|step| (home + step) % towns)
            .filter_map(|town| queue_end(town, ship_type).map(|end| (end, town)))
            .min_by_key(|&(end, _)| end);
        match first {
            Some((0, town)) => return Some((town, ship_type)),
            Some((_, town)) => occupied = occupied.or(Some((town, ship_type))),
            None => {}
        }
    }
    occupied
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn next_free_yard_gets_the_order() {
        assert_eq!(next_yard(9, 33, 3, |town, _| Some(if town == 9 { 500 } else { 0 })), Some((10, 3)));
        assert_eq!(next_yard(9, 33, 3, |_, _| Some(0)), Some((9, 3)));
        // Around the end of the list.
        assert_eq!(next_yard(31, 33, 3, |town, _| (town == 2).then_some(0)), Some((2, 3)));
    }

    #[test]
    fn a_smaller_ship_is_better_than_waiting() {
        let yards = |town, ship_type| match (town, ship_type) {
            (9, _) => Some(500),
            (20, 0..=2) => Some(0),
            _ => None,
        };
        assert_eq!(next_yard(9, 33, 3, yards), Some((20, 2)));
        // Never below a Kraier, unless the game itself plans a Schnigge.
        assert_eq!(next_yard(9, 33, 3, |_, ship_type| (ship_type == 0).then_some(0)), None);
        assert_eq!(next_yard(9, 33, 0, |_, ship_type| (ship_type == 0).then_some(0)), Some((9, 0)));
    }

    #[test]
    fn without_a_free_yard_the_shortest_wait_wins() {
        let queues = |town, _| [None, Some(900), Some(300), Some(300)].get(town as usize).copied().flatten();
        assert_eq!(next_yard(1, 33, 3, queues), Some((2, 3)));
        // The planned ship, if it has to wait anyway.
        assert_eq!(next_yard(0, 2, 3, |town, ship_type| Some(1000 * ship_type + town)), Some((0, 3)));
    }

    #[test]
    fn every_town_is_asked_once_and_none_outside_the_list() {
        for towns in [0, 1, 24, 33, 40] {
            for home in [0, 9, 39, 255] {
                let mut asked = Vec::new();
                let yard = next_yard(home, towns, 1, |town, _| {
                    asked.push(town);
                    None
                });
                asked.sort();
                assert_eq!((yard, asked), (None, (0..towns).collect()));
            }
        }
    }

    fn competitor(merchant: u16, gold: i32, offices: &[u8]) -> Competitor {
        Competitor {
            merchant,
            gold,
            offices: offices.to_vec(),
        }
    }

    fn town(effective_facilities: u32, offices: u32) -> Town {
        Town {
            market_open: true,
            offices,
            effective_facilities,
            ..Town::default()
        }
    }

    #[test]
    fn six_offices_are_no_longer_the_end() {
        let towns: Vec<Town> = (0..10).map(|_| town(5, 3)).collect();
        assert_eq!(next_office(&[competitor(24, 2_000_000, &[0, 1, 2, 3, 4, 5])], &towns), Some((24, 6)));
    }

    #[test]
    fn best_town_is_skipped_if_he_is_already_there() {
        let towns = [town(9, 1), town(5, 1), town(3, 1)];
        assert_eq!(next_office(&[competitor(24, 1_000_000, &[0])], &towns), Some((24, 1)));
    }

    #[test]
    fn next_competitor_gets_his_turn_if_the_richest_is_everywhere() {
        let towns = [town(5, 2), town(5, 1)];
        let competitors = [competitor(24, 9_000_000, &[0, 1]), competitor(25, 1_000_000, &[0])];
        assert_eq!(next_office(&competitors, &towns), Some((25, 1)));
    }

    #[test]
    fn it_ends_when_everybody_is_everywhere() {
        let towns = [town(5, 2), town(5, 2)];
        let competitors = [competitor(24, 9_000_000, &[0, 1]), competitor(25, 9_000_000, &[1, 0])];
        assert_eq!(next_office(&competitors, &towns), None);
    }

    #[test]
    fn gold_counts_per_office() {
        let towns = [town(5, 1), town(5, 1), town(5, 1)];
        let competitors = [competitor(24, 900_000, &[0, 1]), competitor(25, 500_000, &[0])];
        assert_eq!(next_office(&competitors, &towns), Some((25, 1)));
    }

    #[test]
    fn exactly_the_minimum_is_not_enough() {
        let towns = [town(5, 1), town(5, 1)];
        assert_eq!(next_office(&[competitor(24, MIN_GOLD_PER_OFFICE, &[0])], &towns), None);
        assert_eq!(next_office(&[competitor(24, MIN_GOLD_PER_OFFICE + 1, &[0])], &towns), Some((24, 1)));
    }

    #[test]
    fn debt_is_not_wealth() {
        assert_eq!(next_office(&[competitor(24, -50_000, &[])], &[town(5, 0)]), None);
    }

    #[test]
    fn ties_are_resolved_as_in_the_original() {
        let towns = [town(5, 1), town(5, 1)];
        let competitors = [competitor(24, 100_000, &[]), competitor(25, 100_000, &[])];
        assert_eq!(next_office(&competitors, &towns), Some((25, 0)));
    }

    #[test]
    fn rating_follows_the_original() {
        assert_eq!(town(7, 0).rating(), 7000);
        assert_eq!(town(7, 2).rating(), 3500);
        assert_eq!(
            Town {
                market_open: false,
                ..town(7, 2)
            }
            .rating(),
            0
        );
        // 70 of 100 jobs taken is just enough.
        let staffed = |workers| {
            Town {
                workers,
                jobs: 100,
                ..town(7, 2)
            }
            .rating()
        };
        assert_eq!((staffed(69), staffed(70)), (0, 3500));
    }
}
