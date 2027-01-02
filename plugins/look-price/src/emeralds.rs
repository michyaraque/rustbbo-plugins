use crate::offers::nft_offers;
use plugins::prelude::*;
use std::collections::HashMap;

#[derive(Default)]
pub struct Emeralds {
    prices: HashMap<String, (i64, i32, i32)>,
    asked: HashMap<String, i64>,
    last: Option<i64>,
}

impl Emeralds {
    pub fn packet(&mut self, packet: &PacketIn, now: i64) {
        if let Some(offers) = nft_offers(packet.fields()) {
            for offer in offers
                .into_iter()
                .filter(|o| o.price > 0 && !o.code.is_empty())
            {
                let entry = self.prices.entry(offer.code).or_default();
                if entry.0 != now || entry.1 == 0 || offer.price < entry.1 {
                    *entry = (now, offer.price, offer.average);
                }
            }
        }
    }

    pub fn request(&mut self, codes: &[String], now: i64) {
        if self.last.is_some_and(|t| now - t < 3) {
            return;
        }
        for code in codes {
            if self.price(code, now).is_some()
                || self.asked.get(code).is_some_and(|at| now - at < 120)
            {
                continue;
            }
            self.asked.insert(code.clone(), now);
            let token = format!("nft_{code}");
            if let Some(class) = FurniClass::named(&token)
                .filter(|c| c.code == token)
                .or_else(|| FurniClass::named(code))
                .filter(|c| !c.name.is_empty())
            {
                Market.ask(&MarketSearch::named(&class.name));
                self.last = Some(now);
                break;
            }
        }
    }

    pub fn price(&self, code: &str, now: i64) -> Option<(i32, i32)> {
        [code, &format!("nft_{code}")]
            .into_iter()
            .filter_map(|key| self.prices.get(key))
            .filter(|(at, _, _)| now - at < 300)
            .map(|(_, price, avg)| (*price, *avg))
            .min_by_key(|v| v.0)
    }

    pub fn total(&self, codes: &[String], now: i64) -> (usize, i64) {
        codes
            .iter()
            .filter_map(|c| self.price(c, now))
            .fold((0, 0), |(n, sum), (price, _)| {
                (n + 1, sum + i64::from(price))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_product_only_even_when_ids_are_shared() {
        let mut m = Emeralds::default();
        let mut p = PacketIn::new(Incoming::MarketPlaceOffers, Vec::new());
        p.write((
            3,
            ((1, 1, 5), ("other", 7, 1), (1, 60, 2, 1)),
            ((2, 1, 5), ("hat", 7, 1), (40, 60, 50, 1)),
            ((3, 1, 5), ("nft_hat", 9, 1), (30, 60, 35, 1)),
            3,
        ));
        m.packet(&p, 1);
        assert_eq!(m.price("hat", 2), Some((30, 35)));
        assert_eq!(m.total(&["hat".into(), "shirt".into()], 2), (1, 30));
        assert_eq!(m.price("hat", 301), None);
    }
}
