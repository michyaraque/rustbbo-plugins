use plugins::prelude::*;

const EACH: Duration = Duration::from_secs(10);
const MOST: usize = 60;
const TOP: i32 = 44;
const BOTTOM: i32 = 160;
const LEFT: i32 = 34;
const APART: i32 = 6;
const ORANGE: Color = Color::of(0xE8871E);
const INK: Color = Color::of(0x17303C);
const QUIET: Color = Color::of(0x8A9499);

#[plugin]
struct Visits {
    #[skip]
    counts: Vec<i32>,
    #[skip]
    pointed: Option<usize>,
}

#[events]
impl Events for Visits {
    fn room_entered(&mut self) {
        self.counts.clear();
        self.pointed = None;
    }
}

impl Visits {
    fn most(&self) -> i32 {
        self.counts.iter().copied().max().unwrap_or(0).max(4)
    }

    fn place(&self, at: usize) -> Point {
        Point { x: LEFT + at as i32 * APART, y: BOTTOM - self.counts[at] * (BOTTOM - TOP) / self.most() }
    }

    fn draw_line(&self, draw: &mut Sketch) {
        draw.rect((0, 0), (416, 176)).color(Color::WHITE).round(6);
        for part in 0..=2 {
            let (count, y) = (self.most() * part / 2, BOTTOM - (BOTTOM - TOP) * part / 2);
            draw.rect((LEFT, y), (366, 1)).color(Color::of(0xEDF0F0));
            draw.text(count, (16, y)).centred().size(11).color(QUIET);
        }
        let points = (0..self.counts.len()).map(|at| self.place(at));
        draw.path(points).curved().width(3).color(ORANGE).fill_to(BOTTOM);
    }

    fn draw_marker(&self, draw: &mut Sketch, at: usize) {
        let point = self.place(at);
        draw.circle(point, 10).color(ORANGE).opacity(25).smooth().id(1).glide();
        draw.circle(point, 6).color(Color::WHITE).smooth().id(1).glide();
        draw.circle(point, 4).color(ORANGE).smooth().id(1).glide();
        let left = (point.x - 40).clamp(6, 330);
        draw.rect((left, 8), (80, 22)).color(INK).round(6).id(2).glide();
        draw.text(format!("{} people", self.counts[at]), (left + 40, 19)).centred().bold().color(Color::WHITE).id(2).glide();
    }
}

#[actions]
impl Visits {
    #[every(EACH)]
    fn count(&mut self) {
        if self.counts.len() == MOST {
            self.counts.remove(0);
        }
        self.counts.push(Users.all().len() as i32);
    }

    /// Opens the chart.
    #[window("Visits", width = 448)]
    #[command("visits")]
    #[command("visitas")]
    fn chart(&mut self, ui: &mut Ui) {
        if self.counts.len() < 2 {
            ui.text("The chart begins in a few seconds");
            return;
        }
        let touch = ui
            .canvas(416, 176, |draw| {
                draw.layer(&self.counts, |draw| self.draw_line(draw));
                let last = self.counts.len() - 1;
                self.draw_marker(draw, self.pointed.map_or(last, |at| at.min(last)));
            })
            .follow_pointer()
            .touched();
        if let Some(touch) = touch {
            let at = (touch.at.x - LEFT + APART / 2) / APART;
            self.pointed = (touch.gesture != Gesture::Left).then_some(at.max(0) as usize);
        }
    }
}

#[cfg(test)]
mod tests {
    use plugins::testing::Client;

    use super::*;

    #[test]
    fn it_counts_who_comes_and_the_pointer_says_how_many_there_were() {
        let mut client = Client::with(Visits::default());
        assert!(client.open(Visits::CHART).shows("begins in a few seconds"));
        client.enters("Pip");
        client.wait(EACH);
        client.enters("Lulu");
        client.wait(EACH);
        assert_eq!(client.plugin().counts, [1, 2, 3]);
        assert!(client.open(Visits::CHART).shows("3 people"));
        assert!(client.open(Visits::CHART).hover_canvas((LEFT + APART, 90)).shows("2 people"));
    }

    #[test]
    fn another_room_begins_again() {
        let mut client = Client::with(Visits::default());
        client.wait(EACH * 3);
        client.enter_room("Garden");
        assert!(client.plugin().counts.len() < 2);
    }
}
