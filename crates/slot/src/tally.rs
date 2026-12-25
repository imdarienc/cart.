//! Counts deaths in a Super Mario World hack by watching the game's own memory.

/// What Mario is doing, at $7E0071. The game sets it to 9 in the one routine that kills him, however
/// he died, and hacks that restart the level at once still go through it.
const DOING: usize = 0x71;
const DYING: u8 = 9;
/// Which part of the game is running, at $7E0100. The title screen's demo has a number of its own.
const PART: usize = 0x100;
const LEVEL: u8 = 0x14;

/// Watches one game. A state that was loaded, a rewind or a reset is a jump the player made, so what
/// Mario was doing before it is forgotten: a jump into the middle of a death is not another death.
#[derive(Default)]
pub struct Tally {
    before: Option<(u8, u8)>,
}

impl Tally {
    pub fn jumped(&mut self) {
        self.before = None;
    }

    /// Looks at the memory after a frame of play, and says whether Mario died in it.
    pub fn died(&mut self, ram: &[u8]) -> bool {
        let (Some(doing), Some(part)) = (ram.get(DOING), ram.get(PART)) else {
            return false;
        };
        let (doing, part) = (*doing, *part);
        let before = self.before.replace((doing, part));
        doing == DYING
            && before.is_some_and(|(was, then)| was != DYING && (part == LEVEL || then == LEVEL))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(t: &mut Tally, doing: u8, part: u8) -> bool {
        let mut ram = vec![0; 0x20000];
        (ram[DOING], ram[PART]) = (doing, part);
        t.died(&ram)
    }

    #[test]
    fn one_death_counts_once_however_long_it_takes() {
        let mut t = Tally::default();
        assert!(!frame(&mut t, 0, LEVEL));
        assert!(frame(&mut t, DYING, LEVEL));
        assert!(!frame(&mut t, DYING, LEVEL));
        assert!(!frame(&mut t, DYING, 0x0f));
        assert!(!frame(&mut t, 0, 0x11));
        assert!(!frame(&mut t, 0, LEVEL));
        assert!(frame(&mut t, DYING, 0x0f), "the hack restarted at once");
    }

    #[test]
    fn the_title_screens_demo_does_not_count() {
        let mut t = Tally::default();
        assert!(!frame(&mut t, 0, 7));
        assert!(!frame(&mut t, DYING, 7));
    }

    #[test]
    fn a_jump_into_a_death_is_not_another() {
        let mut t = Tally::default();
        frame(&mut t, 0, LEVEL);
        assert!(frame(&mut t, DYING, LEVEL));
        frame(&mut t, 0, LEVEL);
        t.jumped();
        assert!(
            !frame(&mut t, DYING, LEVEL),
            "loaded a state saved mid-death"
        );
        frame(&mut t, 0, LEVEL);
        assert!(frame(&mut t, DYING, LEVEL), "and then died again");
    }

    #[test]
    fn a_core_with_little_memory_is_let_be() {
        assert!(!Tally::default().died(&[9; 16]));
    }
}
