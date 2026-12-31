//! Who founds the next trading office, where, and how long the game waits between two steps.
//!
//! The values and the rating are those of the office event at `0x4de4f0`. What differs from it is
//! noted at the item in question.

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

/// The game handles one competitor per event, so its waiting time is shared by all of them.
/// Dividing it by their number gives every single competitor the pace the game has for all.
pub fn per_competitor(ticks: u32, competitors: usize) -> u32 {
    ticks / competitors.max(1) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn waiting_time_is_shared() {
        assert_eq!(per_competitor(0x2400, 12), 768);
        assert_eq!(per_competitor(0x2400, 0), 0x2400);
    }
}
