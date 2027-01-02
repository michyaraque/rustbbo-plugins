use std::collections::HashMap;

#[derive(Default)]
pub struct Catalog(HashMap<u32, (&'static str, bool)>);

impl Catalog {
    pub fn outfit(&mut self, figure: &str) -> (Vec<String>, Vec<String>) {
        if self.0.is_empty() {
            for line in include_str!("../data/hats.txt").lines() {
                let mut fields = line.split_whitespace();
                if let (Some(id), Some(kind), Some(code)) = (
                    fields.next().and_then(|s| s.parse().ok()),
                    fields.next(),
                    fields.next(),
                ) {
                    self.0.insert(id, (code, kind == "n"));
                }
            }
        }
        let mut regular = Vec::new();
        let mut nfts = Vec::new();
        for part in figure.split('.') {
            if let Some(id) = part.split('-').nth(1).and_then(|s| s.parse::<u32>().ok())
                && let Some(&(code, nft)) = self.0.get(&id)
            {
                let codes = if nft { &mut nfts } else { &mut regular };
                if !codes.iter().any(|known| known == code) {
                    codes.push(code.to_owned());
                }
            }
        }
        (regular, nfts)
    }
}

#[derive(Default)]
pub struct Quote {
    pub asked: i64,
    attempts: u8,
    pub answered: bool,
    pub lowest: Option<i32>,
    pub average: Option<i32>,
}

impl Quote {
    pub fn answer(&mut self, offers: i32, lowest: i32, average: i32) {
        self.answered = true;
        self.attempts = 0;
        self.lowest = (offers > 0 && lowest > 0).then_some(lowest);
        self.average = (average > 0).then_some(average);
    }
}

#[derive(Default)]
pub struct Prices {
    pub quotes: HashMap<String, Quote>,
    last: Option<i64>,
}

impl Prices {
    pub fn request<'a>(&mut self, codes: &'a [String], now: i64) -> Option<&'a str> {
        if self.last == Some(now) {
            return None;
        }
        let code = codes
            .iter()
            .find(|c| !self.quotes.contains_key(*c))
            .or_else(|| {
                codes.iter().find(|c| {
                    let q = &self.quotes[*c];
                    now - q.asked
                        >= match q.attempts {
                            0 => 120,
                            1 => 5,
                            2 => 10,
                            _ => 60,
                        }
                })
            })?;
        self.last = Some(now);
        let q = self.quotes.entry(code.clone()).or_default();
        q.asked = now;
        q.attempts = q.attempts % 3 + 1;
        Some(code)
    }

    pub fn busy(&self, now: i64) -> bool {
        self.last.is_some_and(|t| now - t < 2)
    }

    pub fn total(&self, codes: &[String]) -> (usize, i64) {
        codes
            .iter()
            .filter_map(|code| self.quotes.get(code)?.lowest)
            .fold((0, 0), |(count, sum), price| {
                (count + 1, sum + i64::from(price))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ruth_in_the_demo_room() {
        let figure = "hr-515-33.hd-600-1.ch-635-70.lg-716-66.sh-735-68.cc-6573-73-90.ha-1003-88";
        assert_eq!(
            Catalog::default().outfit(figure).0,
            ["hween_cloth_r26_wizardgarb"]
        );
    }

    #[test]
    fn one_price_per_bundle() {
        assert_eq!(
            Catalog::default()
                .outfit("hd-180-1.ch-3331-2.lg-3334-4.bad.ha-3329-3")
                .0,
            ["clothing_meowtfit", "clothing_flowercrown"]
        );
    }

    #[test]
    fn mixed_look_keeps_nft_bundles_out_of_credit_requests() {
        let (regular, nfts) = Catalog::default().outfit("ch-4950-1.cc-4951-2.ha-3329-3");
        assert_eq!(nfts, ["clothing_nfthabboshirt"]);
        assert_eq!(regular, ["clothing_flowercrown"]);
        let mut prices = Prices::default();
        assert_eq!(prices.request(&regular, 1), Some("clothing_flowercrown"));
        assert_eq!(prices.request(&regular, 2), None);
    }

    #[test]
    fn retries_do_not_block_new_items_or_overwrite_answers() {
        let mut p = Prices::default();
        let codes = ["a".to_string(), "b".to_string()];
        assert_eq!(p.request(&codes, 1), Some("a"));
        assert_eq!(p.request(&codes, 6), Some("b"));
        assert_eq!(p.request(&codes, 7), Some("a"));
        assert!(p.busy(8));
        p.quotes.get_mut("a").unwrap().answer(1, 20, 21);
        assert_eq!(p.request(&codes, 11), Some("b"));
        assert_eq!(p.request(&codes, 20), None);
        assert_eq!(p.request(&codes, 21), Some("b"));
        assert_eq!(p.total(&codes), (1, 20));
    }

    #[test]
    fn only_active_offers_count() {
        let codes = ["a".to_owned(), "b".to_owned()];
        let mut prices = Prices::default();
        assert_eq!(prices.request(&codes, 1), Some("a"));
        assert_eq!(prices.request(&codes, 1), None);
        assert_eq!(prices.request(&codes, 2), Some("b"));
        prices.quotes.get_mut("b").unwrap().answer(0, 100, 25);
        prices.quotes.get_mut("a").unwrap().answer(2, 12, 14);
        assert_eq!(prices.total(&codes), (1, 12));
        assert_eq!(prices.total(&codes[1..]), (0, 0));
        assert_eq!(prices.request(&codes, 120), None);
        assert_eq!(prices.request(&codes, 121), Some("a"));
        assert_eq!(prices.total(&codes), (1, 12));
    }
}
