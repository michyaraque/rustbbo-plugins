use plugins::prelude::*;
use std::collections::{HashMap, VecDeque};

const BATCH_SIZE: usize = 150;

#[derive(Default)]
pub struct Catalog {
    sold: HashMap<u32, (String, bool)>,
    waiting: VecDeque<String>,
    ready: bool,
}

impl Catalog {
    pub fn ask(&mut self) {
        self.waiting = Furniture
            .classes(FurniKind::Clothing)
            .into_iter()
            .map(|class| class.code)
            .collect();
    }

    pub fn go_on(&mut self) -> bool {
        let codes: Vec<_> = self
            .waiting
            .drain(..BATCH_SIZE.min(self.waiting.len()))
            .collect();
        if !codes.is_empty() {
            for (code, details) in codes.iter().zip(Furniture.details(&codes)) {
                if let Some(details) = details {
                    self.add(code, details);
                }
            }
        }
        self.ready = self.waiting.is_empty();
        !self.ready
    }

    fn add(&mut self, code: &str, details: FurniDetails) {
        let nft = code.contains("nft") || details.line.starts_with("nft");
        let code = if nft {
            code.strip_prefix("nft_").unwrap_or(code)
        } else {
            code
        };
        for garment in details.garments {
            let item = self
                .sold
                .entry(garment)
                .or_insert_with(|| (code.to_owned(), nft));
            if item.0 == code && nft {
                item.1 = true;
            }
        }
    }

    pub fn ready(&self) -> bool {
        self.ready
    }

    pub fn outfit(&self, look: &Look) -> (Vec<String>, Vec<String>) {
        let mut regular = Vec::new();
        let mut nfts = Vec::new();
        for garment in look.garments() {
            if let Some((code, nft)) = self.sold.get(&garment.number) {
                let codes = if *nft { &mut nfts } else { &mut regular };
                if !codes.contains(code) {
                    codes.push(code.clone());
                }
            }
        }
        regular.retain(|code| !nfts.contains(code));
        (regular, nfts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look(figure: &str) -> Look {
        Look::new(figure, Gender::Male)
    }

    fn details(ids: &[u32], line: &str) -> FurniDetails {
        FurniDetails {
            garments: ids.to_vec(),
            line: line.into(),
            ..Default::default()
        }
    }

    #[test]
    fn newly_added_clothes_and_bundles_are_discovered_without_a_fixed_list() {
        let mut catalog = Catalog::default();
        catalog.add("new_bundle", details(&[90001, 90002], "new"));
        catalog.add("new_hat", details(&[90003], "new"));
        assert_eq!(
            catalog.outfit(&look("hd-180-1.ch-90001-2.lg-90002-4.bad.ha-90003-3")),
            (vec!["new_bundle".into(), "new_hat".into()], vec![])
        );
    }

    #[test]
    fn nft_aliases_and_metadata_do_not_become_credit_items() {
        let mut catalog = Catalog::default();
        catalog.add("clothing_new", details(&[90001], "nft27"));
        catalog.add("nft_clothing_new", details(&[90002], ""));
        catalog.add("clothing_nft_new", details(&[90003], ""));
        catalog.add("regular_hat", details(&[90004], ""));
        assert_eq!(
            catalog.outfit(&look("ch-90001-1.lg-90002-1.cc-90003-2.ha-90004-3")),
            (
                vec!["regular_hat".into()],
                vec!["clothing_new".into(), "clothing_nft_new".into()]
            )
        );
    }

    #[test]
    fn unknown_and_invalid_garments_are_excluded() {
        let mut catalog = Catalog::default();
        catalog.add("new_hat", details(&[90003], ""));
        assert_eq!(
            catalog.outfit(&look("xx-90003-1.ha-99999-3.hd-180-1")),
            (vec![], vec![])
        );
    }
}
