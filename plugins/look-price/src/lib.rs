use plugins::prelude::*;
mod catalog;
mod emeralds;
mod immutable;
mod json;
mod offers;
mod prices;
use catalog::Catalog;
use emeralds::Emeralds;
use prices::Prices;
use std::time::Duration;

const CATALOG_DELAY: Duration = Duration::from_millis(50);

#[plugin]
struct LookPrice {
    #[skip]
    catalog: Catalog,
    #[skip]
    catalog_timer: Timer,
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

    fn room_entered(&mut self, _: &RoomEntered) {
        self.catalog = Catalog::default();
        self.catalog_timer
            .after(CATALOG_DELAY, |plugin: &mut Self| {
                plugin.catalog.ask();
                plugin.next_catalog_batch();
            });
    }

    fn room_left(&mut self, _: &RoomLeft) {
        self.catalog_timer.stop();
        self.catalog = Catalog::default();
        self.figure.clear();
        self.codes.clear();
        self.nfts.clear();
        self.prices = Prices::default();
        self.emeralds = Emeralds::default();
        self.page = 0;
    }
}

impl LookPrice {
    fn next_catalog_batch(&mut self) {
        self.catalog_timer
            .after(CATALOG_DELAY, |plugin: &mut Self| {
                if plugin.catalog.go_on() {
                    plugin.next_catalog_batch();
                } else {
                    plugin.figure.clear();
                }
            });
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
        if !self.catalog.ready() {
            ui.text("Loading clothing catalog…").small();
            return;
        }
        if self.figure != user.look.figure {
            self.figure = user.look.figure.clone();
            (self.codes, self.nfts) = self.catalog.outfit(&user.look);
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
                .or_else(|| {
                    (index >= size)
                        .then(|| FurniClass::named(format!("nft_{code}")))
                        .flatten()
                })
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

    fn catalog_fixture(client: &mut Client<LookPrice>) {
        let normal = "clothing_flowercrown";
        let nft = "clothing_nft26_snowcoat";
        let token = format!("nft_{nft}");
        let codes = vec![normal.to_owned(), token.clone()];
        client.when(
            || Furniture.class_named(&token),
            Some(FurniClass {
                code: token.clone(),
                name: "NFT Snowcoat".into(),
                ..Default::default()
            }),
        );
        client.when(
            || Furniture.classes(FurniKind::Clothing),
            codes
                .iter()
                .map(|code| FurniClass {
                    code: code.clone(),
                    ..Default::default()
                })
                .collect(),
        );
        client.when(
            || Furniture.details(&codes),
            vec![
                Some(FurniDetails {
                    garments: vec![3329],
                    ..Default::default()
                }),
                Some(FurniDetails {
                    garments: vec![6653, 6654],
                    line: "nft26".into(),
                    ..Default::default()
                }),
            ],
        );
    }

    #[test]
    fn open_panel_refreshes_after_catalog_finishes() {
        let mut client = Client::with(LookPrice::default());
        let mut user = client.enters("Ruth");
        user.look.figure = "ha-90001-1".into();
        let codes: Vec<_> = (0..151).map(|i| format!("new_clothing_{i}")).collect();
        client.when(
            || Furniture.classes(FurniKind::Clothing),
            codes
                .iter()
                .map(|code| FurniClass {
                    code: code.clone(),
                    ..Default::default()
                })
                .collect(),
        );
        client.when(|| Furniture.details(&codes[..150]), vec![None; 150]);
        client.when(
            || Furniture.details(&codes[150..]),
            vec![Some(FurniDetails {
                garments: vec![90001],
                ..Default::default()
            })],
        );
        client.when(|| Furniture.class_named(&codes[150]), None);
        assert!(
            client
                .open_on(LookPrice::OF_USER, &user)
                .shows("Loading clothing catalog…")
        );
        client.wait(Duration::from_millis(100));
        assert!(!client.plugin().catalog.ready());
        assert!(
            client
                .open_on(LookPrice::OF_USER, &user)
                .shows("Loading clothing catalog…")
        );
        client.wait(Duration::from_millis(50));
        assert!(client.plugin().catalog.ready());
        assert!(client.open_on(LookPrice::OF_USER, &user).shows(&codes[150]));
        assert!(client.did(|| Market.ask_prices(&codes[150])));
    }

    #[test]
    fn emerald_prices_work_without_immutable() {
        let mut client = Client::with(LookPrice::default());
        catalog_fixture(&mut client);
        client.wait(Duration::from_millis(100));
        let mut user = client.enters("Ruth");
        user.look.figure = "ch-6653-1.lg-6654-3".into();
        let nft = "clothing_nft26_snowcoat";
        client.when(|| Furniture.class_named(nft), None);
        let mut packet = PacketIn::new(Incoming::MarketPlaceOffers, Vec::new());
        packet.write((
            1,
            ((1, 1, 5), (format!("nft_{nft}"), 7, 1), (32, 60, 37, 1)),
            1,
        ));
        assert!(!client.happens(packet).is_cancelled());
        let mut panel = client.open_on(LookPrice::OF_USER, &user);
        assert!(panel.shows("32 emeralds"));
        assert!(panel.shows("37 emeralds"));
        assert!(!client.did(|| Web.ask(immutable::address_of(nft))));
    }

    #[test]
    fn mixed_panel_keeps_credit_and_immutable_quotes_separate() {
        let mut client = Client::with(LookPrice::default());
        catalog_fixture(&mut client);
        client.wait(Duration::from_millis(100));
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
