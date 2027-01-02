//! The score boards of the Builders Club. The hotel has to be told which scores one shows, as its catalogue does: without it the hotel
//! fails and places nothing. Only the client knows the offer of a furni, so a board is asked for on a tile out of any room, which says
//! what is missing, and the message is put right when the client sends it.

use plugins::prelude::*;

/// The classes of the boards, and how the hotel calls what they show.
const BOARDS: [(&str, &str); 5] = [
    ("highscore_classic", "classic"),
    ("highscore_perteam", "perteam"),
    ("highscore_mostwin", "mostwins"),
    ("highscore_fastesttime", "fastesttime"),
    ("highscore_longesttime", "longesttime"),
];
/// In the order of the colours of their classes: `highscore_classic*1` is of all time.
const PERIODS: [&str; 4] = ["alltime", "daily", "weekly", "monthly"];
/// Further than the side of any room.
const OUT_OF_ROOM: i32 = 1_000;

/// The page, the offer, what else is told, the tile, the direction and whether the player is sure.
type Lending = (i32, i32, String, i32, i32, i32, bool);

/// The number of a score board among all of them, from one on.
fn number(class: &str) -> Option<usize> {
    let (board, period) = class.split_once('*')?;
    let board = BOARDS.iter().position(|(class, _)| *class == board)?;
    let period = period.parse().ok().filter(|period| (1..=PERIODS.len()).contains(period))?;
    Some(board * PERIODS.len() + period)
}

/// The column where a furni of the club is asked for: the same one, but for a score board.
pub fn marked(class: &str, x: i32) -> i32 {
    number(class).map_or(x, |number| x + number as i32 * OUT_OF_ROOM)
}

/// The real column and what the hotel has to be told, when it is a score board.
fn unmarked(x: i32) -> Option<(i32, String)> {
    let index = usize::try_from(x / OUT_OF_ROOM).ok()?.checked_sub(1)?;
    let (_, scores) = BOARDS.get(index / PERIODS.len())?;
    Some((x % OUT_OF_ROOM, format!("{scores},{}", PERIODS[index % PERIODS.len()])))
}

/// Puts right what the client is about to ask for.
pub fn complete(packet: &mut PacketOut) {
    let Some((page, offer, _, x, y, direction, is_sure)) = packet.read::<Lending>() else { return };
    if let Some((x, scores)) = unmarked(x) {
        packet.write((page, offer, scores, x, y, direction, is_sure));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(class: &str, x: i32) -> Lending {
        let mut packet = PacketOut::new(Outgoing::BuildersClubPlaceRoomItem, Vec::new());
        packet.write((-1, 21_332, String::new(), marked(class, x), 19, 2, false));
        complete(&mut packet);
        packet.read().unwrap()
    }

    #[test]
    fn a_score_board_is_asked_for_with_what_it_shows() {
        let told = |class| {
            let (page, offer, scores, x, y, direction, is_sure) = sent(class, 7);
            assert_eq!((page, offer, x, y, direction, is_sure), (-1, 21_332, 7, 19, 2, false));
            scores
        };
        assert_eq!(told("highscore_longesttime*1"), "longesttime,alltime");
        assert_eq!(told("highscore_mostwin*2"), "mostwins,daily");
        assert_eq!(told("highscore_classic*4"), "classic,monthly");
        assert_eq!(told("highscore_perteam*3"), "perteam,weekly");
        for other in ["chair", "highscore_classic", "highscore_classic*5", "highscore_classic*0", "queue_tile1*8"] {
            assert_eq!(told(other), "", "{other} goes as it is");
        }
    }
}
