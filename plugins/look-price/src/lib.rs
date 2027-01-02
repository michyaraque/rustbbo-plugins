use plugins::prelude::*;
mod emeralds;
mod immutable;
mod json;
mod offers;
mod prices;
use emeralds::Emeralds;
use prices::{Catalog, Prices};

#[plugin]
struct LookPrice {
    #[skip]
    catalog: Catalog,
    #[skip]
    prices: Prices,
    #[skip]
    emeralds: Emeralds,
    #[skip]
    listings: immutable::Listings,
    #[skip]
    figure: String,
    #[skip]
    codes: Vec<String>,
    #[skip]
    nfts: Vec<String>,
    #[skip]
    page: usize,
    folded: bool,
    use_immutable: bool,
}

#[events]
impl Events for LookPrice {
    #[packets(Incoming::MarketPlaceOffers)]
    fn packet_in(&mut self, packet: &mut PacketIn) {
        self.emeralds.packet(packet, Clock.seconds());
    }

    fn web_page(&mut self, page: &WebPage) {
        if self.use_immutable {
            self.listings.page(page);
        }
    }

    fn market_prices(&mut self, prices: &MarketPrices) {
        if let Some(quote) = self.prices.quotes.get_mut(&prices.class) {
            quote.answer(prices.offers, prices.lowest, prices.average);
        }
    }

    fn room_left(&mut self, _: &RoomLeft) {
        self.prices = Prices::default();
        self.emeralds = Emeralds::default();
        self.page = 0;
    }
}

fn label(key: &str) -> String {
    Hotel.translate(key.to_owned())
}

#[actions]
impl LookPrice {
    #[settings]
    fn options(&mut self, ui: &mut Ui) {
        if ui
            .toggle("Show Immutable prices in USD", &mut self.use_immutable)
            .changed()
            && !self.use_immutable
        {
            self.listings = immutable::Listings::default();
        }
        ui.text("When enabled, only NFT product codes are sent to Immutable. The avatar name and look stay private.").small();
    }

    #[panel(Panel::User, "Look prices", if !user.look.figure.is_empty())]
    fn of_user(&mut self, ui: &mut Ui, user: User) {
        if self.figure != user.look.figure {
            self.figure = user.look.figure.clone();
            (self.codes, self.nfts) = self.catalog.outfit(&self.figure);
            self.page = 0;
        }
        if self.codes.is_empty() && self.nfts.is_empty() {
            ui.text("No market clothing identified").small();
            return;
        }
        if ui
            .link(if self.folded {
                "Show prices"
            } else {
                "Hide prices"
            })
            .clicked()
        {
            self.folded = !self.folded;
        }
        if self.folded {
            return;
        }
        let now = Clock.seconds();
        if let Some(code) = self.prices.request(&self.codes, now) {
            Market.ask_prices(code);
        }

        let (count, sum) = self.prices.total(&self.codes);
        let size = self.codes.len();
        if count == size && size > 0 {
            ui.text(format!("{} · {sum} cr", label("Total"))).bold();
        } else if count > 0 {
            ui.text(format!("{} {count}/{size} · {sum} cr", label("Subtotal")))
                .bold();
        }
        if !self.nfts.is_empty() {
            if self.use_immutable {
                self.listings.ask(&self.nfts, now);
            }
            if !self.prices.busy(now) {
                self.emeralds.request(&self.nfts, now);
            }
            let (priced, amount) = self.emeralds.total(&self.nfts, now);
            let n = self.nfts.len();
            if priced == n {
                ui.text(format!("NFT · {amount} {}", label("emeralds")))
                    .bold();
            } else if priced > 0 {
                ui.text(format!("NFT {priced}/{n} · {amount} {}", label("emeralds")))
                    .bold();
            } else {
                ui.text(format!("{} NFT", n)).small();
            }
        }
        let pages = (size + self.nfts.len()).div_ceil(3);
        if pages > 1 {
            ui.row(|ui| {
                if ui.link("<").clicked() {
                    self.page = (self.page + pages - 1) % pages;
                }
                ui.text(format!("{} / {pages}", self.page + 1));
                if ui.link(">").clicked() {
                    self.page = (self.page + 1) % pages;
                }
            });
        }
        for (index, code) in self
            .codes
            .iter()
            .chain(&self.nfts)
            .enumerate()
            .skip(self.page * 3)
            .take(3)
        {
            ui.separator();
            let name = FurniClass::named(code)
                .map(|class| class.name)
                .filter(|name| !name.is_empty())
                .unwrap_or_else(|| code.clone());
            if index >= size {
                ui.text(format!("[NFT] {name}")).bold();
                if let Some((min, avg)) = self.emeralds.price(code, now) {
                    ui.text(format!("{} {min} {}", label("Min."), label("emeralds")))
                        .small();
                    if avg > 0 {
                        ui.text(format!("{} {avg} {}", label("Avg."), label("emeralds")))
                            .small();
                    }
                }
                if self.use_immutable {
                    ui.text(self.listings.line(code, now)).small();
                } else if self.emeralds.price(code, now).is_none() {
                    ui.text("No confirmed emerald price").small();
                }
                continue;
            }
            ui.text(name).bold();
            let line = match self.prices.quotes.get(code) {
                Some(q) if q.answered => {
                    let mut line = q.lowest.map_or_else(
                        || label("No offers"),
                        |value| format!("{} {value} cr", label("Min.")),
                    );
                    if let Some(avg) = q.average {
                        line.push_str(&format!(" · {} {avg} cr", label("Avg.")));
                    }
                    line
                }
                Some(q) if now - q.asked >= 15 => label("No response"),
                _ => "…".to_owned(),
            };
            ui.text(line).small();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plugins::testing::Client;

    #[test]
    fn emerald_prices_work_without_immutable() {
        let mut client = Client::with(LookPrice::default());
        let mut user = client.enters("Ruth");
        user.look.figure = "ch-6653-1.lg-6654-3".into();
        let nft = "clothing_nft26_snowcoat";
        client.when(|| Furniture.class_named(nft), None);
        let mut packet = PacketIn::new(Incoming::MarketPlaceOffers, Vec::new());
        packet.write((1, ((1, 1, 5), (nft, 7, 1), (32, 60, 37, 1)), 1));
        assert!(!client.happens(packet).is_cancelled());
        let mut panel = client.open_on(LookPrice::OF_USER, &user);
        assert!(panel.shows("32 emeralds"));
        assert!(panel.shows("37 emeralds"));
        assert!(!client.did(|| Web.ask(immutable::address_of(nft))));
    }

    #[test]
    fn mixed_panel_keeps_credit_and_immutable_quotes_separate() {
        let mut client = Client::with(LookPrice::default());
        let mut user = client.enters("Ruth");
        user.look.figure = "ha-3329-3.ch-6653-1.lg-6654-3".into();
        let normal = "clothing_flowercrown";
        let nft = "clothing_nft26_snowcoat";
        let url = immutable::address_of(nft);
        for code in [normal, nft] {
            client.when(|| Furniture.class_named(code), None);
        }
        assert!(
            client
                .open_on(LookPrice::OF_USER, &user)
                .shows("No confirmed emerald price")
        );
        assert!(!client.did(|| Web.ask(&url)));
        client
            .open(LookPrice::OPTIONS)
            .toggle("Show Immutable prices in USD");
        client.open_on(LookPrice::OF_USER, &user);
        assert!(client.did(|| Market.ask_prices(normal)));
        assert!(!client.did(|| Market.ask_prices(nft)));
        assert!(client.did(|| Web.ask(&url)));
        client.happens(MarketPrices {
            name: normal.into(),
            class: normal.into(),
            average: 22,
            lowest: 19,
            offers: 2,
            days: vec![],
        });
        client.page_answers(&url,r#"{"result":[{"market":{"floor_listing":{"price_details":{"converted_prices":{"USD":"3.25"}}}}}]}"#);
        let mut panel = client.open_on(LookPrice::OF_USER, &user);
        assert!(panel.shows("19 cr"));
        assert!(panel.shows("3.25 USD"));
        client
            .open(LookPrice::OPTIONS)
            .toggle("Show Immutable prices in USD");
        assert!(!client.open_on(LookPrice::OF_USER, &user).shows("3.25 USD"));
    }
}
