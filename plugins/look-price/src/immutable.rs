use crate::json;
use plugins::prelude::*;
use std::collections::HashMap;
const COLLECTIONS: [&str; 5] = [
    "0x33976ee1477c75171b2b34814d75ebc37413e589",
    "0xdbf185750d135ea5581f9853db9f9657fb843a62",
    "0xb7727da90019d072a5f8fdd58ff4522f796a20c5",
    "0x2da5094f8c6cd42f5b3b24803f998a28b40a398f",
    "0xe06f06a4128373ecc5444881a6a26fc18723487a",
];

fn dollars_of(price: &[u8]) -> Option<f64> {
    let dollars: f64 = json::text(json::value(json::value(price, "converted_prices")?, "USD")?)?
        .parse()
        .ok()?;
    (dollars.is_finite() && dollars > 0.0).then_some(dollars)
}

#[derive(Default, Clone, Copy)]
pub struct Outside {
    pub is_there: bool,
    pub lowest: Option<f64>,
    pub sold: Option<(f64, i64)>,
}

impl Outside {
    fn of(page: &[u8]) -> Option<Self> {
        let stacks = json::items(json::value(page, "result")?)?;
        let mut last: Option<(&str, &[u8])> = None;
        let mut lowest: Option<f64> = None;
        for market in stacks
            .iter()
            .filter_map(|stack| json::value(stack, "market"))
        {
            let price = json::value(market, "floor_listing")
                .and_then(|listing| dollars_of(json::value(listing, "price_details")?));
            lowest = lowest.into_iter().chain(price).reduce(f64::min);
            let trade = json::value(market, "last_trade")
                .and_then(|trade| Some((json::text(json::value(trade, "created_at")?)?, trade)));
            last = last.into_iter().chain(trade).max_by_key(|(date, _)| *date);
        }
        let sold = last.and_then(|(date, trade)| {
            let prices = json::items(json::value(trade, "price_details")?)?;
            Some((dollars_of(prices.first()?)?, day_of(date)?))
        });
        Some(Self {
            is_there: !stacks.is_empty(),
            lowest,
            sold,
        })
    }
}

fn day_of(date: &str) -> Option<i64> {
    let mut parts = date
        .get(..10)?
        .split('-')
        .map(|part| part.parse::<i64>().ok());
    let (year, month, day) = (parts.next()??, parts.next()??, parts.next()??);
    let (year, month) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    Some(
        year * 365 + year.div_euclid(4) - year.div_euclid(100)
            + year.div_euclid(400)
            + (month * 153 + 2) / 5
            + day
            - 1
            - 719_468,
    )
}

pub fn address_of(code: &str) -> String {
    let plain: String = code
        .chars()
        .filter(|letter| letter.is_ascii_alphanumeric() || matches!(letter, '_' | '-' | '*' | '.'))
        .collect();
    let mut codes = vec![plain.replace('*', "%2A")];
    codes.extend(plain.contains('*').then(|| plain.replace('*', "_")));
    if !plain.starts_with("nft_") {
        codes.push(format!("nft_{plain}"));
    }
    let codes = codes
        .iter()
        .map(|code| format!("%22{code}%22"))
        .collect::<Vec<_>>()
        .join("%2C");
    let collections: String = COLLECTIONS
        .iter()
        .map(|collection| format!("&contract_address={collection}"))
        .collect();
    let traits = format!(
        "%7B%22productCode%22%3A%7B%22values%22%3A%5B{codes}%5D%2C%22condition%22%3A%22eq%22%7D%7D"
    );
    format!(
        "https://api.immutable.com/v1/chains/imtbl-zkevm-mainnet/search/stacks?page_size=200&sort_by=cheapest_first{collections}&traits={traits}"
    )
}

#[derive(Default)]
pub struct Listings {
    queries: HashMap<String, (i64, Option<Option<Outside>>)>,
    last: Option<i64>,
}

impl Listings {
    pub fn ask(&mut self, codes: &[String], now: i64) {
        if self.last == Some(now) {
            return;
        }
        if let Some(code) = codes.iter().find(|code| {
            self.queries.get(*code).is_none_or(|(at, result)| {
                now - at
                    >= if matches!(result, Some(Some(_))) {
                        600
                    } else {
                        60
                    }
            })
        }) {
            self.last = Some(now);
            self.queries.insert(code.clone(), (now, None));
            Web.ask(address_of(code));
        }
    }

    pub fn page(&mut self, page: &WebPage) {
        if let Some((_, (_, answer))) = self
            .queries
            .iter_mut()
            .find(|(code, (_, result))| result.is_none() && address_of(code) == page.address)
        {
            *answer = Some(match &page.answer {
                Answer::Fine(body) => Outside::of(body),
                _ => None,
            });
        }
    }

    pub fn line(&self, code: &str, now: i64) -> String {
        match self.queries.get(code) {
            Some((_, Some(Some(info)))) => {
                if let Some(value) = info.lowest {
                    format!("Immutable · {value:.2} USD")
                } else if let Some((value, _)) = info.sold {
                    format!("{} · {value:.2} USD", Hotel.translate("Last sale"))
                } else if info.is_there {
                    Hotel.translate("Immutable: no listings")
                } else {
                    Hotel.translate("NFT not indexed")
                }
            }
            Some((at, answer)) if answer.is_some() || now - at >= 12 => {
                Hotel.translate("Immutable unavailable")
            }
            _ => "Immutable …".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn separates_sales_from_current_listings() {
        let p=Outside::of(br#"{"result":[{"market":{"floor_listing":{"price_details":{"converted_prices":{"USD":"2.50"}}},"last_trade":{"created_at":"2026-01-03","price_details":[{"converted_prices":{"USD":"0.80"}}]}}},{"market":{"floor_listing":{"price_details":{"converted_prices":{"USD":"1.75"}}}}}]}"#).unwrap();
        assert_eq!(p.lowest, Some(1.75));
        assert_eq!(p.sold.unwrap().0, 0.8);
        assert!(!Outside::of(br#"{"result":[]}"#).unwrap().is_there);
        assert!(Outside::of(br#"{"error":"unavailable"}"#).is_none());
    }
}
