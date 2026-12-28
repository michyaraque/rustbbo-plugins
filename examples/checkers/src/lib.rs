use plugins::prelude::*;

const SIDE: i32 = 40;
const SQUARES: i32 = 8;
const LIGHT: Color = Color::of(0xDFE6E2);
const DARK: Color = Color::of(0x5B7F8F);

#[saved]
#[derive(Copy, Eq)]
struct Piece {
    x: i32,
    y: i32,
    is_red: bool,
    is_king: bool,
    is_taken: bool,
}

impl Piece {
    fn middle(&self) -> Point {
        Point { x: self.x * SIDE + SIDE / 2, y: self.y * SIDE + SIDE / 2 }
    }

    fn colors(&self) -> (Color, Color) {
        if self.is_red { (Color::of(0xD8503F), Color::of(0x9C2F24)) } else { (Color::of(0xF4EAD2), Color::of(0xB9A67C)) }
    }
}

fn first_pieces() -> Vec<Piece> {
    let squares = (0..SQUARES).flat_map(|y| (0..SQUARES).map(move |x| (x, y)));
    let taken = squares.filter(|(x, y)| (x + y) % 2 == 1 && !(3..5).contains(y));
    taken.map(|(x, y)| Piece { x, y, is_red: y > 4, is_king: false, is_taken: false }).collect()
}

#[plugin]
struct Checkers {
    #[default(first_pieces())]
    pieces: Vec<Piece>,
    is_the_turn_of_white: bool,
}

impl Checkers {
    fn at(&self, x: i32, y: i32) -> Option<usize> {
        self.pieces.iter().position(|piece| !piece.is_taken && (piece.x, piece.y) == (x, y))
    }

    /// Moves a piece if it can go there. When it cannot, it stays where it was and the client slides it back.
    fn play(&mut self, number: usize, x: i32, y: i32) {
        let piece = self.pieces[number];
        let (across, down) = (x - piece.x, y - piece.y);
        let is_inside = (0..SQUARES).contains(&x) && (0..SQUARES).contains(&y);
        let goes_forward = piece.is_king || (down < 0) == piece.is_red;
        if piece.is_red == self.is_the_turn_of_white || !is_inside || !goes_forward || self.at(x, y).is_some() {
            return;
        }
        match (across.abs(), down.abs()) {
            (1, 1) => {}
            (2, 2) => {
                let jumped = self.at(piece.x + across / 2, piece.y + down / 2);
                let Some(jumped) = jumped.filter(|other| self.pieces[*other].is_red != piece.is_red) else { return };
                self.pieces[jumped].is_taken = true;
            }
            _ => return,
        }
        let end = if piece.is_red { 0 } else { SQUARES - 1 };
        self.pieces[number] = Piece { x, y, is_king: piece.is_king || y == end, ..piece };
        self.is_the_turn_of_white = piece.is_red;
    }
}

fn draw_squares(draw: &mut Sketch) {
    for (x, y) in (0..SQUARES).flat_map(|y| (0..SQUARES).map(move |x| (x, y))) {
        draw.rect((x * SIDE, y * SIDE), (SIDE as u32, SIDE as u32)).color(if (x + y) % 2 == 1 { DARK } else { LIGHT });
    }
}

#[actions]
impl Checkers {
    /// Opens the board.
    #[window("Checkers", width = 352)]
    #[command("checkers")]
    #[command("damas")]
    fn board(&mut self, ui: &mut Ui) {
        let touch = ui
            .canvas(320, 320, |draw| {
                draw.layer("squares", draw_squares);
                for (number, piece) in (0..).zip(&self.pieces).filter(|(_, piece)| !piece.is_taken) {
                    let (middle, (color, edge)) = (piece.middle(), piece.colors());
                    draw.circle(middle + Point { x: 0, y: 3 }, 16).color(edge).smooth().id(number).draggable().glide();
                    draw.circle(middle, 16).color(color).smooth().id(number).draggable().glide();
                    let inside = if piece.is_king { Color::of(0xF2C230) } else { color };
                    draw.circle(middle, 9).color(inside).border(edge).smooth().id(number).draggable().glide();
                }
            })
            .touched();
        if let Some((number, by)) = touch.and_then(|touch| touch.dropped()) {
            let to = self.pieces[number as usize].middle() + by;
            self.play(number as usize, to.x.div_euclid(SIDE), to.y.div_euclid(SIDE));
        }
        ui.row(|ui| {
            ui.text(if self.is_the_turn_of_white { "White moves" } else { "Red moves" }).bold();
            if ui.button("New game").confirm("Do you want to begin again?").clicked() {
                self.pieces = first_pieces();
                self.is_the_turn_of_white = false;
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;

    fn square(x: i32, y: i32) -> Point {
        Point { x: x * SIDE + SIDE / 2, y: y * SIDE + SIDE / 2 }
    }

    fn drag(client: &mut Client<Checkers>, from: (i32, i32), to: (i32, i32)) {
        client.open(Checkers::BOARD).drag_canvas([square(from.0, from.1), square(to.0, to.1)]);
    }

    #[test]
    fn each_player_moves_forward_in_turn() {
        let mut client = Client::with(Checkers::default());
        drag(&mut client, (1, 2), (0, 3));
        assert!(client.open(Checkers::BOARD).shows("Red moves"), "white has to wait");
        drag(&mut client, (0, 5), (0, 4));
        assert!(client.plugin().at(0, 5).is_some(), "it only goes to the dark squares");
        drag(&mut client, (0, 5), (1, 4));
        assert!(client.plugin().at(1, 4).is_some() && client.open(Checkers::BOARD).shows("White moves"));
    }

    #[test]
    fn a_piece_that_is_jumped_over_is_taken() {
        let mut client = Client::with(Checkers::default());
        drag(&mut client, (2, 5), (3, 4));
        drag(&mut client, (1, 2), (2, 3));
        drag(&mut client, (3, 4), (1, 2));
        assert_eq!(client.plugin().pieces.iter().filter(|piece| piece.is_taken).count(), 1);
        assert!(client.plugin().at(2, 3).is_none());
    }

    #[test]
    fn the_one_that_gets_to_the_end_goes_backwards_too() {
        let piece = |y| Piece { x: 1, y, is_red: true, is_king: false, is_taken: false };
        let mut client = Client::with(Checkers { pieces: vec![piece(1)], is_the_turn_of_white: false });
        drag(&mut client, (1, 1), (0, 0));
        assert!(client.plugin().pieces[0].is_king);
        client.open(Checkers::BOARD).click("New game");
        client.say_yes();
        assert_eq!(client.plugin().pieces.len(), 24);
    }
}
